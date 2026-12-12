use mw_library::{Library, Source};
#[test]
fn stable_pages_match_filtered_exhaustive_catalog() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("tile.obj");
    let lib = Library::open(tmp.path().join("lib")).unwrap();
    for i in 0..19 {
        std::fs::write(&source, format!("o place{i}\nv 1 2 {i}\n")).unwrap();
        let meta = Source {
            title: if i % 3 == 0 {
                format!("Tile Münd {i}")
            } else {
                format!("Münd tile {i}")
            },
            creator: (i % 2).to_string(),
            ..Default::default()
        };
        lib.import(&source, meta).unwrap();
    }
    for q in [
        "",
        "tile",
        "name:münd",
        "-name:1",
        "ext:obj -creator:3",
        "empty-no-match",
    ] {
        let expected: Vec<_> = lib
            .search(q)
            .unwrap()
            .into_iter()
            .filter(|a| a.source.creator == "0")
            .collect();
        let matcher = Library::matcher(q);
        for a in lib.list().unwrap() {
            assert_eq!(matcher(&a, &a.search_document()).is_some(), a.matches(q))
        }
        for pos in [0, 1, 3, 6, 9, 10, usize::MAX] {
            for size in [0, 1, 3, 17, usize::MAX] {
                let (page, n) = lib
                    .search_page(q, pos, size, |a| a.source.creator == "0")
                    .unwrap();
                assert_eq!(n, expected.len());
                assert_eq!(
                    page,
                    expected
                        .iter()
                        .skip(pos)
                        .take(size)
                        .cloned()
                        .collect::<Vec<_>>()
                )
            }
        }
    }
}
