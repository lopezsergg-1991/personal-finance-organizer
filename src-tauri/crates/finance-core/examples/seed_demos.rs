//! Materialize inspectable, synthetic databases in a fresh temporary directory.
//! No real app database is opened and existing files are never reset.
use finance_core::{Store, demo_scenarios};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::Builder::new().prefix("pfo-demo-").tempdir()?;
    for scenario in demo_scenarios()? {
        // Fixed IDs from bundled fixtures, not user-controlled paths.
        if !matches!(
            scenario.id.as_str(),
            "single-income" | "dual-income" | "deficit" | "irregular" | "empty"
        ) {
            return Err("Unknown bundled demo scenario".into());
        }
        let path = dir.path().join(format!("{}.sqlite", scenario.id));
        let mut store = Store::open(&path)?;
        store.create_setup(&scenario.setup)?;
        assert_eq!(store.load_setup()?.as_ref(), Some(&scenario.setup));
        println!(
            "{}: {}",
            scenario.title,
            path.file_name().unwrap().to_string_lossy()
        );
    }
    println!(
        "Synthetic demo databases (no real data): {}",
        dir.keep().display()
    );
    Ok(())
}
