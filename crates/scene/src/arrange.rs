use super::edit::{convert_keys, descendants};
use super::placement::translate;
use super::*;

/// World-space coordinate to edit. The other two coordinates are preserved.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    X,
    Y,
    Z,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum Arrangement {
    /// Match each pivot to the selected anchor.
    Align { anchor: Id },
    /// Distribute pivots evenly, retaining both endpoints.
    Distribute,
    /// Space object bounds evenly while retaining the two outer faces.
    EqualGaps,
}

impl Scene {
    pub(super) fn ungroup_in(
        &mut self,
        id: Id,
        worlds: &BTreeMap<Id, World>,
        index: usize,
    ) -> Result<()> {
        let group = &self.nodes[index];
        if group.kind != Kind::Group || !group.components.is_empty() {
            return Err("Select a plain group. Keep groups with animation, events or terrain settings intact.".into());
        }
        let branch = descendants(self, id);
        if branch.len() == 1 {
            return Err("The group has no children".into());
        }
        if branch.iter().any(|child| worlds[child].locked) {
            return Err("The group includes a locked branch".into());
        }
        let group = self.nodes.remove(index);
        for node in self.nodes.iter_mut().filter(|n| n.parent == Some(id)) {
            node.parent = group.parent;
            node.visible &= group.visible;
            let pose = group.transform;
            if pose.rotation == [0.; 3] && pose.scale == [1.; 3] {
                translate(node, pose.position.into());
            } else {
                let matrix = pose.matrix();
                node.transform = Transform::from_matrix(matrix * node.transform.matrix())?;
                convert_keys(node, matrix)?;
            }
        }
        Ok(())
    }

    pub(super) fn arrange_selection(
        &mut self,
        ids: &[Id],
        axis: Axis,
        operation: Arrangement,
    ) -> Result<()> {
        let selection: BTreeSet<_> = ids.iter().copied().collect();
        if ids.len() < 2 || selection.len() != ids.len() {
            return Err("Select two or more distinct objects".into());
        }
        let worlds = self.worlds()?;
        let mut objects = Vec::with_capacity(ids.len());
        let mut active = None;
        for row in self.layout_in(&worlds)? {
            if active.is_some_and(|depth| row.depth <= depth) {
                active = None;
            }
            if selection.contains(&row.id) {
                if active.is_some() {
                    return Err("Align a branch or its children separately".into());
                }
                active = Some(row.depth);
                objects.push(row);
            }
            if active.is_some() && row.locked {
                return Err("Selection includes a locked branch".into());
            }
        }
        if objects.len() != ids.len() {
            return Err("Selection contains a missing object".into());
        }
        let k = axis as usize;
        objects.sort_by(|a, b| a.center[k].total_cmp(&b.center[k]));
        let first = objects[0];
        let last = objects[objects.len() - 1];
        let mut target = first.center[k];
        let intervals = (objects.len() - 1) as f32;
        let gap = match operation {
            Arrangement::Align { anchor } => {
                if !selection.contains(&anchor) {
                    return Err("The alignment anchor must be selected".into());
                }
                target = worlds[&anchor].matrix.w_axis[k];
                0.
            }
            Arrangement::Distribute => (last.center[k] - first.center[k]) / intervals,
            Arrangement::EqualGaps => {
                let total = objects.iter().map(|row| row.size[k]).sum::<f32>();
                target -= first.size[k] * 0.5;
                let available = last.center[k] + last.size[k] * 0.5 - target - total;
                if available < -1e-5 {
                    return Err("Move the outer objects farther apart to make room".into());
                }
                available.max(0.) / intervals
            }
        };
        if !gap.is_finite() {
            return Err("Spacing exceeds the supported range".into());
        }
        for row in objects {
            let width = if operation == Arrangement::EqualGaps {
                row.size[k]
            } else {
                0.
            };
            if matches!(operation, Arrangement::Align { .. })
                || (row.id != first.id && row.id != last.id)
            {
                let node = &mut self.nodes[row.index];
                let mut delta = Vector::ZERO;
                delta[k] = target + width * 0.5 - row.center[k];
                if let Some(parent) = node.parent {
                    delta = worlds[&parent].matrix.inverse().transform_vector3(delta);
                }
                translate(node, delta);
            }
            target += width + gap;
        }
        Ok(())
    }
}

impl Editor {
    /// Remove a plain grouping node while keeping each child's authored pose, hierarchy and keys.
    pub fn ungroup(&mut self, id: Id) -> Result<()> {
        self.apply(Command::Ungroup { id })
    }
    /// Align or distribute a selection in a single undoable operation.
    pub fn arrange(&mut self, ids: &[Id], axis: Axis, operation: Arrangement) -> Result<()> {
        self.apply(Command::Arrange {
            ids: ids.to_vec(),
            axis,
            operation,
        })
    }
}
