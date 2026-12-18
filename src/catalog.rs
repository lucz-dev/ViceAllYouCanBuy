//! Compile the price and display name from the same inventory the VISE script uses.
use std::sync::Mutex;
pub struct Entry {
    pub key: u32,
    pub name: &'static str,
    pub price: u32,
}
include!(concat!(env!("OUT_DIR"), "/inventory.rs"));
pub fn catalog() -> &'static [Entry] {
    ENTRIES
}
pub fn shown(e: &Entry) -> String {
    e.name.to_owned()
}
pub fn vehicle_price(key: u32) -> Option<u32> {
    catalog().iter().find(|e| e.key == key).map(|e| e.price)
}
static STATUS: Mutex<String> = Mutex::new(String::new());
pub fn status(text: impl Into<String>) {
    *STATUS.lock().unwrap_or_else(|e| e.into_inner()) = text.into();
}
pub fn status_text() -> String {
    STATUS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
#[test]
fn catalog_matches_dealers() {
    assert_eq!(catalog().len(), 76);
    for slug in crate::shop::showroom::STOCK.iter().copied().flatten() {
        let id = crate::shop::spec_item_of(slug).unwrap();
        assert!(vehicle_price(id).unwrap() > 0);
    }
    assert_eq!(
        vehicle_price(crate::shop::spec_item_of("primo").unwrap()),
        Some(1800)
    );
    assert_eq!(vehicle_price(0), None);
}
