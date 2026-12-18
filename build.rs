//! Build the native allowlist and prices directly from the shipped Luau rows.
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::PathBuf,
};
fn main() {
    const SCRIPT: &str = "scripts/vice_all_you_can_buy.luau";
    println!("cargo:rerun-if-changed={SCRIPT}");
    println!("cargo:rerun-if-changed=src/vehicles.tsv");
    let specs: BTreeMap<_, _> = include_str!("src/vehicles.tsv")
        .lines()
        .map(|line| {
            let (key, slug) = line.split_once('\t').unwrap();
            (
                slug,
                u32::from_str_radix(key.trim_start_matches("0x"), 16).unwrap(),
            )
        })
        .collect();
    let mut models = BTreeMap::new();
    let mut bikes = BTreeSet::new();
    let mut dealers = Vec::new();
    let script = fs::read_to_string(SCRIPT).unwrap();
    for block in script.split("stock={").skip(1) {
        let mut local = Vec::new();
        for line in block
            .split_once("}},")
            .expect("unclosed dealer inventory")
            .0
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let fields: Vec<_> = line
                .strip_prefix('{')
                .and_then(|s| s.strip_suffix("},"))
                .expect("invalid vehicle row")
                .split(',')
                .map(|s| s.trim().trim_matches('"'))
                .collect();
            let [slug, name, price, category] = fields[..] else {
                panic!("invalid row: {line}")
            };
            assert!(
                !local.contains(&slug) && !name.is_empty() && !category.is_empty(),
                "duplicate or empty row: {line}"
            );
            let id = specs[slug];
            let price = price.parse::<u32>().unwrap();
            assert!(price > 0);
            let offer = (slug, name, price, category);
            if let Some(old) = models.insert(id, offer) {
                assert_eq!(offer, old, "conflicting offers for {slug}")
            }
            if category == "Motorcycles" {
                bikes.insert(slug);
            }
            local.push(slug);
        }
        assert!(!local.is_empty());
        dealers.push(format!("&{local:?}"));
    }
    assert_eq!(dealers.len(), 4);
    assert_eq!(models.len(), specs.len(), "incomplete inventory");
    let mut out = format!(
        "pub(crate) const STOCK:[&[&str];4]=[{}];\npub(crate) const MOTORCYCLES:&[&str]=&{:?};\n",
        dealers.join(","),
        bikes.into_iter().collect::<Vec<_>>()
    );
    out.push_str("pub static ENTRIES:&[Entry]=&[\n");
    for (key, (_, name, price, _)) in models {
        out.push_str(&format!(
            "Entry{{key:{key},name:{name:?},price:{price}}},\n"
        ));
    }
    out.push_str("];\n");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("inventory.rs"),
        out,
    )
    .unwrap();
}
