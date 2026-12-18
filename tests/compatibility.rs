//! Optional local compatibility check, no game code is executed.
#[test]
#[ignore = "Set VICE_TITLE_IMAGE to the local game image"]
fn installed_image() {
    let path = std::env::var_os("VICE_TITLE_IMAGE").expect("missing VICE_TITLE_IMAGE");
    let bytes = std::fs::read(path).unwrap();
    let image = modsig::Image::from_file(&bytes).unwrap();
    let report = modsig::resolve_all(&image);
    let known = report.by_legacy();
    let mut keys = std::collections::BTreeSet::new();
    for file in std::fs::read_dir("src").unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let src = std::fs::read_to_string(path).unwrap();
        for r in src.split("Addr(0x").skip(1) {
            let code = r.split(')').next().unwrap().replace('_', "");
            let id = u32::from_str_radix(&code, 16).unwrap();
            assert!(known.contains_key(&id), "Unresolved game call {id:x}");
            keys.insert(id);
        }
    }
    assert!(keys.len() > 40);
    println!(
        "Verified {} dealership references, {} resolved game entries",
        keys.len(),
        report.found()
    );
}
