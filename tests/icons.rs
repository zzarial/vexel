use vexel::icons::{Icon, IconPack};
use vexel::{Element, ElementData, Style};

const ICONS: IconPack = IconPack::new("demo", &[Icon::new("folder", "\u{e100}")]);

#[test]
fn active_pack_glyphs_work_in_existing_button_labels() {
    let folder = ICONS.with_font(true).resolve("folder").unwrap();
    let label = format!("{folder} open modal");
    let button = Element::button("open", &label, Style::default());

    let ElementData::ButtonData { label } = button.data else {
        panic!("expected a button");
    };
    assert_eq!(label, "\u{e100} open modal");
}

#[test]
fn missing_font_omits_the_icon() {
    assert_eq!(ICONS.with_font(false).resolve("folder").unwrap(), "");
}

#[test]
fn unknown_icons_report_their_name_and_pack() {
    let error = ICONS.resolve("unknown").unwrap_err();
    assert_eq!(error.pack, "demo");
    assert_eq!(error.name, "unknown");
}
