//! A scene showing every widget in every state that can be drawn without a pointer or focus.

use rune::{Color, El, col, row};
use rune_kit::ComboboxEvent;

use super::Ui;
use super::assets::Asset;
use super::field::FieldId;
use super::layout::scrolling;
use super::theme::LARGE;
use super::widgets::{
    Column, Glyph, SPECIAL_OUTPUTS, blocks, button, disabled_button, explained, glyph,
    small_button, value,
};
use crate::app::{App, Page, Tab};
use crate::fixtures::main::{
    ASSEMBLER, FRAME_WORKS, IRON_PLATE, MAKE_SCREWS, PLATE_MILL, PLATES_TO_FRAME_WORKS,
};
use crate::fixtures::process;
use crate::model::edit::{Edit, MachineEdit, ProcessEdit, Record, TransferEdit};
use crate::model::query::{Icon, RowIcon, grouped_facilities, sorted_facilities, sorted_recipes};
use crate::model::{SpecialOutput, TransferId};

const OPEN: &str = "gallery-recipe";

pub fn scene(app: &mut App) {
    app.gallery = true;
    app.go(Page::Facilities(Some(PLATE_MILL)));
    app.toggle_collapsed(Tab::Facilities, "Raw materials".into());
    app.confirming_delete = true;
    app.focused_grid = Some("lit".into());
    app.draft_mut(FieldId::FacilityCategory(FRAME_WORKS))
        .replace_text("Being typed");
    app.menu_mut(OPEN)
        .step(ComboboxEvent::Toggle { current: None });
}

pub fn view(ui: &Ui) -> El {
    let plan = &ui.app.plan;

    let names = |key| {
        ui.grid(key, ["Name", "Category", "Notes"].map(Column::share))
            .row([
                ui.field(FieldId::FacilityName(FRAME_WORKS)),
                ui.field(FieldId::FacilityCategory(FRAME_WORKS)),
                ui.field(FieldId::FacilityNotes(FRAME_WORKS)),
            ])
            .build()
    };

    let columns = [
        Column::share("Process"),
        Column::fixed("Machines", 92.0),
        Column::fixed("Amplified", 40.0).picture(Asset::Amplifier),
        Column::fixed("", 46.0),
    ];
    let rows = [
        (OPEN, 1, Some(MAKE_SCREWS), false),
        ("gallery-empty", 2, None, true),
    ];
    let processes = rows.into_iter().fold(
        ui.grid("processes", columns).on_add("Add process", |_| {}),
        |grid, (key, n, recipe, amplified)| {
            let id = process(FRAME_WORKS, n);
            let edit = move |change| Edit::Process(FRAME_WORKS, id, change);
            let step = |key: &str, symbol| small_button(key, "Step", symbol, 20.0, |_, _| {});
            grid.removable_row(
                Record::Process(FRAME_WORKS, id),
                "Remove process",
                [
                    ui.dropdown(
                        key,
                        "Recipe",
                        recipe,
                        || sorted_recipes(plan),
                        move |id| edit(ProcessEdit::Recipe(id)),
                    ),
                    ui.field(FieldId::ProcessMachines(FRAME_WORKS, id)),
                    ui.check_box(&format!("{key}-amplified"), "Amplified", amplified, {
                        move |on| edit(ProcessEdit::Amplified(on))
                    }),
                    row()
                        .gap(4.0)
                        .child(step("previous", Glyph::Previous))
                        .child(step("next", Glyph::Next)),
                ],
            )
        },
    );
    let missing = ui
        .derived_grid(
            "missing",
            [Column::share("Missing"), Column::fixed("Required", 214.0)],
        )
        .row([ui.named(IRON_PLATE), value("30")]);

    let places = ui
        .grid("places", ["Source", "Special output"].map(Column::share))
        .row([
            ui.dropdown(
                "gallery-source",
                "Source",
                Some(PLATE_MILL),
                || sorted_facilities(plan),
                |id| Edit::Transfer(PLATES_TO_FRAME_WORKS, TransferEdit::From(id)),
            ),
            ui.dropdown(
                "gallery-special",
                "Special output",
                Some(Some(SpecialOutput::Coupons)),
                || SPECIAL_OUTPUTS.to_vec(),
                |output| Edit::Machine(ASSEMBLER, MachineEdit::SpecialOutput(output)),
            ),
        ]);

    let small = [
        ("small-add", Glyph::Plus),
        ("small-remove", Glyph::Minus),
        ("small-previous", Glyph::Previous),
        ("small-next", Glyph::Next),
    ]
    .map(|(key, symbol)| small_button(key, "Small", symbol, 28.0, |_, _| {}));
    let symbols = [
        Glyph::Arrow,
        Glyph::Expanded,
        Glyph::Collapsed,
        Glyph::Dropdown,
    ];
    let icons = [
        Icon::Part(IRON_PLATE),
        Icon::Special(SpecialOutput::Power),
        Icon::Special(SpecialOutput::Transport),
        Icon::Special(SpecialOutput::Coupons),
    ];
    let buttons = row()
        .gap(8.0)
        .center_y()
        .child(button("enabled", "Enabled", |_, _| {}))
        .child(disabled_button("disabled", "Disabled"))
        .children(small)
        .children(symbols.map(|symbol| glyph(symbol, 32.0, Color::WHITE)))
        .children(icons.map(|icon| {
            ui.row_icon(&RowIcon {
                icon,
                rate: Some(12.5),
            })
        }));

    let list = ui.list(grouped_facilities(plan), |id| {
        let name = &plan.facilities[&id].name;
        ui.list_row(Page::Facilities(Some(id)), name, value(name))
    });
    let empty = ui.list::<()>(Vec::new(), |()| unreachable!("an empty list has no rows"));
    let empty = col().w_full().child(empty);
    let count = ui.labelled(
        "count",
        "A label over a large field",
        ui.field_sized(FieldId::Augmenters, LARGE),
    );
    let detail = blocks([
        names("unlit"),
        names("lit"),
        places.build(),
        buttons,
        ui.delete_bar(Record::Transfer(TransferId(uuid::Uuid::nil())), None),
        // Last, so that its open dropdown covers nothing else.
        explained(processes.build(), Some(missing.build())),
    ]);
    let lists = blocks([list, empty, count]);
    scrolling("gallery".into(), ui.list_and_detail(lists, Some(detail)))
}
