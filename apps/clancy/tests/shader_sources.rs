#[path = "../build_support/shader_sources.rs"]
mod shader_sources;

#[test]
fn missing_replacement_sources_are_an_error() {
    let root = std::env::temp_dir().join(format!(
        "clancy-build-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock after Unix epoch")
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).expect("temporary test directory");
    let missing = root.join("missing-replacement-sources");
    let error = shader_sources::source_files(&missing).unwrap_err();
    let _ = std::fs::remove_dir_all(&root);
    assert!(error.contains("cannot read replacement shader sources"));
    assert!(error.contains(&*missing.to_string_lossy()));
}

#[test]
fn an_error_while_listing_is_an_error() {
    let sources = std::path::Path::new("shaders/replace");
    let entries = vec![
        Ok(sources.join("0123456789abcdef.compute.views")),
        Err(std::io::Error::other("injected read error")),
        Ok(sources.join("fedcba9876543210.pixel.hlsl")),
    ];
    let error = shader_sources::collect_paths(sources, entries.into_iter()).unwrap_err();
    assert!(error.contains("cannot enumerate replacement shader sources"));
    assert!(error.contains("injected read error"));
}

#[test]
fn a_full_listing_keeps_every_path() {
    let sources = std::path::Path::new("shaders/replace");
    let paths = vec![
        sources.join("0123456789abcdef.compute.views"),
        sources.join("fedcba9876543210.pixel.hlsl"),
    ];
    let listed = shader_sources::collect_paths(sources, paths.clone().into_iter().map(Ok)).unwrap();
    assert_eq!(listed, paths);
}

/// AMD's Windows driver removes the device (0x887A0020) when it compiles a program with a
/// function call left in its DXIL, and the pipeline workers share that device with the title:
/// no replacement may keep a function out of line.
#[test]
fn no_replacement_keeps_a_function_out_of_line() {
    let shaders = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shaders");
    let sources: Vec<_> = ["replace", "replace-unguarded"]
        .into_iter()
        .flat_map(|dir| shader_sources::source_files(&shaders.join(dir)).unwrap())
        .filter(|path| path.extension().is_some_and(|e| e == "hlsl" || e == "hlsli"))
        .collect();
    assert!(!sources.is_empty());
    for path in sources {
        let source = std::fs::read_to_string(&path).unwrap();
        // Code only: a comment may name the attribute.
        let code = source.lines().any(|line| line.split("//").next().unwrap().contains("noinline"));
        assert!(!code, "{}", path.display());
    }
}

/// Each source kept from before its hit reads were guarded (`shaders/replace-unguarded`) is
/// one of a replacement in `shaders/replace` (the build takes it as that one's variant), which
/// differs from it and has its hit reads behind a `[branch]`.
#[test]
fn every_unguarded_source_has_its_replacement() {
    let shaders = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shaders");
    let kept: Vec<_> = shader_sources::source_files(&shaders.join("replace-unguarded"))
        .unwrap()
        .into_iter()
        .filter(|path| path.extension().is_some_and(|e| e == "hlsl"))
        .collect();
    assert!(!kept.is_empty());
    for path in kept {
        let name = path.file_name().unwrap();
        let guarded = shaders.join("replace").join(name);
        assert!(guarded.is_file(), "{} has no replacement {}", path.display(), guarded.display());
        let old = std::fs::read_to_string(&path).unwrap();
        let new = std::fs::read_to_string(&guarded).unwrap();
        assert_ne!(old, new, "{} is the same as its replacement", path.display());
        assert!(new.contains("[branch]"), "{} has no branch on a hit", guarded.display());
    }
}
