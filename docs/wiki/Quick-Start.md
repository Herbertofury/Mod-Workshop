# Quick start

This is the first native Rust development checkpoint, not the complete graphical studio. Install stable Rust and run `cargo test --workspace`. No owned-game files are changed by these commands.

```sh
cargo run -p mw -- profiles
cargo run -p mw -- --vault ./my-vault asset import ./source.png --origin "My original" --rights "owned"
cargo run -p mw -- --vault ./my-vault asset list
cargo run -p mw -- --vault ./my-vault asset verify ORIGINAL_ID
cargo run -p mw -- --vault ./my-vault asset attach-variant ORIGINAL_ID ./sims-version.png --target sims4 --target-version YOUR_GAME_BUILD --recipe "My converter version and settings" --quality-changes "Explicit target adjustments"
cargo run -p mw -- --vault ./my-vault asset restore ORIGINAL_ID ./restored.png
```

`attach-variant` records an already created derivative. It does not yet convert, render or certify compatibility. Import only assets you are entitled to use; keep local vaults out of source control. `verify` checks stored bytes and `restore` refuses to overwrite an existing path.
