#![forbid(unsafe_code)]

use tool::*;

fn main() {
    let path = std::env::var("PATH").unwrap_or_default();
    let tools = scan_path(&path);
    let mut kinds: std::collections::BTreeMap<String, usize> = Default::default();
    let mut interps: std::collections::BTreeMap<String, usize> = Default::default();
    for t in tools.values() {
        *kinds.entry(format!("{:?}", t.kind)).or_default() += 1;
        if let Some(i) = &t.interpreter {
            *interps.entry(i.clone()).or_default() += 1;
        }
    }
    println!("PATH tools: {}", tools.len());
    for (k, n) in &kinds {
        println!("  {k}: {n}");
    }
    println!("top interpreters:");
    let mut v: Vec<_> = interps.into_iter().collect();
    v.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    for (i, n) in v.iter().take(8) {
        println!("  {i}: {n}");
    }
    let shadows = find_shadows(&path);
    println!("shadowed names: {}", shadows.len());
    for (name, paths) in shadows.iter().take(8) {
        println!("  {name}: {} copies", paths.len());
    }
}
