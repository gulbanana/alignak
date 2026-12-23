//! The Facilities page.

use rune::{El, row};

use super::Ui;
use super::assets::Asset;
use super::field::{End, FieldId};
use super::theme::CELL_GAP;
use super::widgets::{Column, Glyph, blocks, explained, small_button, value};
use crate::app::new_id;
use crate::model::balance::{balance, machine_counts};
use crate::model::edit::{Edit, ProcessEdit, Record, TransferEdit};
use crate::model::format::{quantity, usage};
use crate::model::power::facility_power;
use crate::model::query::{
    alternates, grouped_facilities, local_parts, sorted_facilities, sorted_recipes,
};
use crate::model::{FacilityId, PartId, Process, ProcessId, Transfer, TransferId};

pub fn view(ui: &Ui, selected: Option<FacilityId>) -> El {
    let list = ui.list(grouped_facilities(&ui.app.plan), |id| ui.facility_row(id));
    ui.list_and_detail(list, selected.map(|id| detail(ui, id)))
}

fn detail(ui: &Ui, id: FacilityId) -> El {
    let plan = &ui.app.plan;
    let balance = balance(plan, id);
    let machines = machine_counts(plan, id)
        .into_iter()
        .map(|(title, count)| (title, count.to_string()));
    let power = ("Power Usage", usage(facility_power(plan, id)));
    blocks([
        names(ui, id),
        processes(ui, id),
        explained(
            transfers(ui, id, End::Input),
            derived(ui, "missing", ["Missing", "Required"], &balance.missing),
        ),
        explained(
            transfers(ui, id, End::Output),
            derived(ui, "excess", ["Excess", "Available"], &balance.excess),
        ),
        ui.totals("totals", machines.chain([power])),
        ui.delete_bar(Record::Facility(id), None),
    ])
}

fn names(ui: &Ui, id: FacilityId) -> El {
    let columns = if ui.narrow {
        ["Name", "Category", "Notes"].map(Column::share)
    } else {
        [
            Column::fixed("Name", 190.0),
            Column::fixed("Category", 150.0),
            Column::share("Notes"),
        ]
    };
    let fields = [
        FieldId::FacilityName(id),
        FieldId::FacilityCategory(id),
        FieldId::FacilityNotes(id),
    ];
    ui.grid("names", columns)
        .row(fields.map(|field| ui.field(field)))
        .build()
}

fn processes(ui: &Ui, facility: FacilityId) -> El {
    let columns = [
        Column::share("Process"),
        Column::fixed("Machines", if ui.narrow { 60.0 } else { 92.0 }),
        Column::fixed("Shards", 64.0),
        Column::fixed("Amplified", 40.0).picture(Asset::Amplifier),
        Column::fixed("", 46.0),
    ];
    let grid = ui
        .grid("process", columns)
        .on_add("Add process", move |app| {
            app.edit(Edit::AddProcess(facility, ProcessId(new_id())));
        });
    let processes = &ui.app.plan.facilities[&facility].processes;
    processes
        .iter()
        .fold(grid, |grid, (&id, process)| {
            let cells = process_cells(ui, facility, id, process);
            grid.removable_row(Record::Process(facility, id), "Remove process", cells)
        })
        .build()
}

fn process_cells(ui: &Ui, facility: FacilityId, id: ProcessId, process: &Process) -> [El; 5] {
    let plan = &ui.app.plan;
    let key = |cell| format!("{id:?}-{cell}");
    let edit = move |change| Edit::Process(facility, id, change);
    let step = |cell, label, symbol, recipe| {
        small_button(&key(cell), label, symbol, 20.0, move |app, _| {
            app.edit(edit(ProcessEdit::Recipe(recipe)));
        })
    };
    let alternates = process.recipe.and_then(|recipe| alternates(plan, recipe));
    let steps = alternates.map(|to| {
        [
            step(
                "previous",
                "Previous alternate",
                Glyph::Previous,
                to.previous,
            ),
            step("next", "Next alternate", Glyph::Next, to.next),
        ]
    });
    [
        ui.dropdown(
            &key("recipe"),
            "Recipe",
            process.recipe,
            || sorted_recipes(plan),
            move |recipe| edit(ProcessEdit::Recipe(recipe)),
        ),
        ui.field(FieldId::ProcessMachines(facility, id)),
        ui.field(FieldId::ProcessShards(facility, id)),
        ui.check_box(&key("amplified"), "Amplified", process.amplified, {
            move |on| edit(ProcessEdit::Amplified(on))
        }),
        row().gap(CELL_GAP).children(steps.into_iter().flatten()),
    ]
}

fn transfers(ui: &Ui, facility: FacilityId, end: End) -> El {
    let plan = &ui.app.plan;
    let (key, title, other, add, remove) = match end {
        End::Input => ("input", "Input", "Source", "Add input", "Remove input"),
        End::Output => (
            "output",
            "Output",
            "Destination",
            "Add output",
            "Remove output",
        ),
    };
    let (quantity, widths) = if ui.narrow {
        ("Per minute", [92.0, 112.0])
    } else {
        ("Quantity (per minute)", [170.0, 150.0])
    };
    let columns = [
        Column::share(title),
        Column::fixed(quantity, widths[0]),
        Column::fixed(other, widths[1]),
    ];
    let grid = ui.grid(key, columns).on_add(add, move |app| {
        let id = TransferId(new_id());
        app.edit(match end {
            End::Input => Edit::AddInput(facility, id),
            End::Output => Edit::AddOutput(facility, id),
        });
    });
    let transfers: Vec<_> = match end {
        End::Input => plan.inputs(facility).collect(),
        End::Output => plan.outputs(facility).collect(),
    };
    transfers
        .into_iter()
        .fold(grid, |grid, (id, transfer)| {
            let cells = transfer_cells(ui, key, end, id, transfer);
            grid.removable_row(Record::Transfer(id), remove, cells)
        })
        .build()
}

/// `grid` keeps the dropdowns apart when a facility sends to itself, which shows a transfer twice.
fn transfer_cells(ui: &Ui, grid: &str, end: End, id: TransferId, transfer: &Transfer) -> [El; 3] {
    let plan = &ui.app.plan;
    let (label, other) = match end {
        End::Input => ("Source", transfer.from),
        End::Output => ("Destination", transfer.to),
    };
    let parts = || {
        transfer
            .from
            .map_or(Vec::new(), |from| local_parts(plan, from))
    };
    [
        ui.dropdown(
            &format!("{grid}-{id:?}-part"),
            "Part",
            transfer.part,
            parts,
            move |part| Edit::Transfer(id, TransferEdit::Part(part)),
        ),
        ui.field(FieldId::TransferRate(id, end)),
        ui.dropdown(
            &format!("{grid}-{id:?}-other"),
            label,
            other,
            || sorted_facilities(plan),
            move |other| {
                Edit::Transfer(
                    id,
                    match end {
                        End::Input => TransferEdit::From(other),
                        End::Output => TransferEdit::To(other),
                    },
                )
            },
        ),
    ]
}

/// Amounts worked out from the rest of the page. Nothing if there are none.
fn derived(ui: &Ui, key: &str, titles: [&str; 2], rates: &[(PartId, f64)]) -> Option<El> {
    let [part, amount] = titles;
    // The amounts line up with the quantities in the grid above.
    let columns = if ui.narrow {
        [Column::share(part), Column::fixed("Per minute", 208.0)]
    } else {
        [
            Column::share(part),
            Column::fixed(format!("{amount} (per minute)"), 324.0),
        ]
    };
    let grid = rates
        .iter()
        .fold(ui.derived_grid(key, columns), |grid, &(part, rate)| {
            grid.row([ui.named(part), value(&quantity(rate))])
        });
    (!rates.is_empty()).then(|| grid.build())
}

#[cfg(test)]
mod tests {
    use rune::Key;

    use super::*;
    use crate::app::Page;
    use crate::fixtures::main::*;
    use crate::fixtures::{
        alternates as alternates_fixture, amplified, generator, half_filled, process,
        special_outputs,
    };
    use crate::model::edit::{MachineEdit, RecipeEdit};
    use crate::model::{Facility, MachineId, Plan, RecipeId};
    use crate::ui::testing::{NARROW, WIDE, Window, option};
    use crate::ui::theme::theme;

    const FRAME_WORKS_PAGE: Page = Page::Facilities(Some(FRAME_WORKS));
    const PLATES: FieldId = FieldId::TransferRate(PLATES_TO_FRAME_WORKS, End::Input);

    fn set(window: &mut Window, field: FieldId, text: &str) {
        window.click_field(field);
        window.retype(text);
        window.press(Key::Enter);
    }

    fn choose(window: &mut Window, dropdown: &str, choice: impl std::fmt::Debug) {
        window.click(&format!("{dropdown}-trigger"));
        window.click(&option(dropdown, choice));
    }

    fn row(facility: FacilityId) -> String {
        Page::Facilities(Some(facility)).key()
    }

    /// The text inside an element, in reading order.
    fn texts(window: &Window, key: &str) -> Vec<String> {
        let within = format!("{key}/");
        let elements = window.0.elements().into_iter();
        elements
            .filter(|element| element.path.contains(&within))
            .filter_map(|element| element.text)
            .collect()
    }

    /// The parts a dropdown offers, leaving it closed.
    fn offered(window: &mut Window, dropdown: &str, parts: &[PartId]) -> Vec<PartId> {
        window.click(&format!("{dropdown}-trigger"));
        let has = |part: &PartId| window.has(&option(dropdown, *part));
        let offered = parts.iter().copied().filter(has).collect();
        window.press(Key::Escape);
        offered
    }

    #[test]
    fn adding_editing_and_deleting() {
        let mut window = Window::open(NARROW, Page::Facilities(None));
        window.click("add");
        let Page::Facilities(Some(id)) = window.app().page() else {
            panic!("the new facility is selected");
        };
        assert_eq!(window.app().plan.facilities[&id], Facility::default());

        set(&mut window, FieldId::FacilityName(id), "Annex");
        set(&mut window, FieldId::FacilityCategory(id), "Assembly");
        set(&mut window, FieldId::FacilityNotes(id), "up the hill");
        let expected = Facility {
            name: "Annex".into(),
            category: "Assembly".into(),
            notes: "up the hill".into(),
            ..Facility::default()
        };
        assert_eq!(window.app().plan.facilities[&id], expected);
        // It has moved to the first group, and uses no power.
        assert_eq!(texts(&window, &row(id)), ["Annex", "", "up the hill"]);

        window.click("delete");
        window.click("delete-confirm");
        assert_eq!(window.app().plan, plan());
        assert_eq!(window.app().page(), Page::Facilities(None));
    }

    #[test]
    fn processes_come_and_go() {
        let depot = |window: &Window| window.app().plan.facilities[&DEPOT].processes.clone();
        let mut window = Window::open(WIDE, Page::Facilities(Some(DEPOT)));
        window.click("process-add");
        let (&id, added) = depot(&window)
            .first_key_value()
            .map(|(id, p)| (id, p.clone()))
            .unwrap();
        assert_eq!(added, Process::default());

        choose(&mut window, &format!("{id:?}-recipe"), MAKE_IRON_INGOT);
        set(&mut window, FieldId::ProcessMachines(DEPOT, id), "1.5");
        set(&mut window, FieldId::ProcessShards(DEPOT, id), "2");
        window.click(&format!("{id:?}-amplified"));
        let expected = Process {
            recipe: Some(MAKE_IRON_INGOT),
            machines: 1.5,
            shards: 2,
            amplified: true,
        };
        assert_eq!(depot(&window)[&id], expected);

        window.click(&format!("{:?}-remove", Record::Process(DEPOT, id)));
        assert_eq!(window.app().plan, plan());
    }

    #[test]
    fn inputs_and_outputs_come_and_go() {
        let mut window = Window::open(WIDE, Page::Facilities(Some(ROD_MILL)));
        for (grid, end, part) in [
            ("input", End::Input, IRON_PLATE),
            ("output", End::Output, IRON_ROD),
        ] {
            window.click(&format!("{grid}-add"));
            let (&id, _) = window.app().plan.transfers.last_key_value().unwrap();
            choose(&mut window, &format!("{grid}-{id:?}-other"), PLATE_MILL);
            choose(&mut window, &format!("{grid}-{id:?}-part"), part);
            set(&mut window, FieldId::TransferRate(id, end), "7.5");
            let (from, to) = match end {
                End::Input => (PLATE_MILL, ROD_MILL),
                End::Output => (ROD_MILL, PLATE_MILL),
            };
            let expected = Transfer {
                from: Some(from),
                to: Some(to),
                part: Some(part),
                rate: 7.5,
            };
            assert_eq!(window.app().plan.transfers[&id], expected);
            window.click(&format!("{:?}-remove", Record::Transfer(id)));
            assert_eq!(window.app().plan, plan());
        }
    }

    #[test]
    fn stepping_through_alternates() {
        use alternates_fixture::*;
        let page = Page::Facilities(Some(SCREW_SHOP));
        let mut window = Window::open_plan(alternates_fixture::plan(), WIDE, page);
        let id = process(SCREW_SHOP, 0);
        let recipe = |window: &Window| {
            window.app().plan.facilities[&SCREW_SHOP].processes[&id]
                .recipe
                .unwrap()
        };
        let mut step = |to: &str, times: usize| -> Vec<RecipeId> {
            let click = |_| {
                window.click(&format!("{id:?}-{to}"));
                recipe(&window)
            };
            (0..times).map(click).collect()
        };
        let forward = [BULK_SCREWS, CAST_SCREWS, STEEL_SCREWS];
        assert_eq!(step("next", 3), forward);
        let backward = [CAST_SCREWS, BULK_SCREWS, STEEL_SCREWS];
        assert_eq!(step("previous", 3), backward);

        // A steel beam can only be made one way.
        choose(&mut window, &format!("{id:?}-recipe"), MAKE_STEEL_BEAM);
        assert!(!window.has(&format!("{id:?}-previous")));
        assert!(!window.has(&format!("{id:?}-next")));
    }

    #[test]
    fn a_transfer_offers_the_parts_its_source_has() {
        let all: Vec<_> = plan().parts.into_keys().collect();
        let mut window = Window::open(WIDE, FRAME_WORKS_PAGE);
        window.click("input-add");
        let (&id, _) = window.app().plan.transfers.last_key_value().unwrap();
        let (part, other) = (format!("input-{id:?}-part"), format!("input-{id:?}-other"));
        assert_eq!(offered(&mut window, &part, &all), []);

        // Every facility is a possible source, this one included.
        window.click(&format!("{other}-trigger"));
        for facility in plan().facilities.keys() {
            assert!(window.has(&option(&other, facility)));
        }
        window.click(&option(&other, SMELTERY));
        assert_eq!(offered(&mut window, &part, &all), [IRON_ORE, IRON_INGOT]);
        choose(&mut window, &other, ROD_MILL);
        assert_eq!(offered(&mut window, &part, &all), [IRON_INGOT, IRON_ROD]);

        let output = format!("output-{FRAMES_TO_DEPOT:?}-part");
        let local = [
            IRON_PLATE,
            IRON_ROD,
            SCREWS,
            REINFORCED_IRON_PLATE,
            MODULAR_FRAME,
        ];
        assert_eq!(offered(&mut window, &output, &all), local);
    }

    #[test]
    fn a_transfer_is_edited_from_either_end() {
        let sent = FieldId::TransferRate(PLATES_TO_FRAME_WORKS, End::Output);
        let mut window = Window::open(WIDE, Page::Facilities(Some(PLATE_MILL)));
        set(&mut window, sent, "75");
        window.click(&row(FRAME_WORKS));
        assert_eq!(
            texts(&window, "input")[4..7],
            ["105", "Rod Mill", "Iron Plate"]
        );
        assert_eq!(texts(&window, "input")[7..], ["75", "Plate Mill"]);
        assert_eq!(texts(&window, "missing")[2..], ["Iron Plate", "15"]);

        set(&mut window, PLATES, "50");
        window.click(&row(PLATE_MILL));
        assert_eq!(
            texts(&window, "output")[3..],
            ["Iron Plate", "50", "Frame Works"]
        );
        assert_eq!(texts(&window, "excess")[2..], ["Iron Plate", "10"]);
    }

    /// Its transfer is on screen twice.
    #[test]
    fn a_facility_can_send_to_itself() {
        let mut window = Window::open(NARROW, FRAME_WORKS_PAGE);
        let id = FRAMES_TO_DEPOT;
        choose(&mut window, &format!("output-{id:?}-other"), FRAME_WORKS);
        for (end, text) in [(End::Input, "11"), (End::Output, "12")] {
            let field = FieldId::TransferRate(id, end);
            window.click_field(field);
            assert_eq!(window.focus(), Some(field.key()));
            window.retype(text);
            window.press(Key::Tab);
            let shown = [texts(&window, "input"), texts(&window, "output")].concat();
            let shown = shown.iter().filter(|shown| *shown == text);
            assert_eq!(shown.count(), 2);
        }
        choose(&mut window, &format!("input-{id:?}-part"), SCREWS);
        assert_eq!(window.app().plan.transfers[&id].part, Some(SCREWS));
        // What it sends itself changes nothing.
        assert_eq!(texts(&window, "excess")[2..], ["Modular Frame", "10"]);
        window.click(&format!("output/{:?}/{0:?}-remove", Record::Transfer(id)));
        assert!(!window.app().plan.transfers.contains_key(&id));
    }

    #[test]
    fn missing_and_excess_follow_the_numbers() {
        let mut window = Window::open(WIDE, FRAME_WORKS_PAGE);
        let list_row = row(FRAME_WORKS);
        assert_eq!(texts(&window, "missing")[2..], ["Iron Plate", "30"]);
        assert_eq!(texts(&window, "excess")[2..], ["Modular Frame", "2"]);
        // Even though it is selected.
        assert_eq!(window.fill(&list_row), theme().secondary);

        set(&mut window, PLATES, "90");
        assert!(!window.has("missing"));
        assert_eq!(window.fill(&list_row), theme().raised);
        let frames = FieldId::TransferRate(FRAMES_TO_DEPOT, End::Output);
        set(&mut window, frames, "10");
        assert!(!window.has("excess"));

        set(&mut window, PLATES, "100");
        assert!(!window.has("missing"));
        assert_eq!(texts(&window, "excess")[2..], ["Iron Plate", "10"]);
        set(&mut window, frames, "11.5");
        assert_eq!(texts(&window, "missing")[2..], ["Modular Frame", "1.5"]);
        window.click("Facilities");
        assert_eq!(window.fill(&list_row), theme().secondary);
    }

    #[test]
    fn totals_count_machines_and_power() {
        let mut window = Window::open(WIDE, FRAME_WORKS_PAGE);
        let totals = [
            "Assemblers",
            "8",
            "Constructors",
            "5",
            "Power Usage",
            "137.6 MW",
        ];
        assert_eq!(texts(&window, "totals"), totals);
        window.click(&row(PLATE_MILL));
        let id = process(PLATE_MILL, 0);
        let power = |window: &Window| texts(window, "totals").pop().unwrap();
        assert_eq!(power(&window), "12.0 MW");
        set(&mut window, FieldId::ProcessMachines(PLATE_MILL, id), "1");
        set(&mut window, FieldId::ProcessShards(PLATE_MILL, id), "1");
        assert_eq!(power(&window), "6.8 MW");
        window.click(&format!("{id:?}-amplified"));
        assert_eq!(power(&window), "27.3 MW");
        assert!(texts(&window, &row(PLATE_MILL)).contains(&power(&window)));

        // A generator's power has a sign, and a lone kind of machine its plural.
        let page = Page::Facilities(Some(generator::POWER_PLANT));
        let window = Window::open_plan(generator::plan(), NARROW, page);
        let totals = ["Coal Generators", "3", "Power Usage", "+187.5 MW"];
        assert_eq!(texts(&window, "totals"), totals);
        assert!(texts(&window, &row(generator::POWER_PLANT)).contains(&"+187.5 MW".into()));
    }

    /// Ten kinds of machine, with names too long for a column.
    fn many_machines() -> Plan {
        let mut plan = generator::plan();
        for n in 0..10 {
            let machine = MachineId(new_id());
            let recipe = RecipeId(new_id());
            let process = ProcessId(new_id());
            let name = format!("Exceedingly Long Machine {n}");
            for edit in [
                Edit::AddMachine(machine),
                Edit::Machine(machine, MachineEdit::Name(name)),
                Edit::AddRecipe(recipe),
                Edit::Recipe(recipe, RecipeEdit::Machine(machine)),
                Edit::AddProcess(generator::POWER_PLANT, process),
                Edit::Process(generator::POWER_PLANT, process, ProcessEdit::Recipe(recipe)),
            ] {
                plan.apply(edit).unwrap();
            }
        }
        plan
    }

    #[test]
    fn everything_fits() {
        for (plan, facility, size) in [
            (plan(), FRAME_WORKS, (360.0, 480.0)),
            (many_machines(), generator::POWER_PLANT, WIDE),
            (many_machines(), generator::POWER_PLANT, NARROW),
            (half_filled::plan(), half_filled::WORKSHOP, WIDE),
            (half_filled::plan(), half_filled::WORKSHOP, NARROW),
            (special_outputs::plan(), special_outputs::HUB, WIDE),
            (special_outputs::plan(), special_outputs::HUB, NARROW),
            (amplified::plan(), amplified::FOUNDRY, WIDE),
            (amplified::plan(), amplified::FOUNDRY, NARROW),
        ] {
            let window = Window::open_plan(plan, size, Page::Facilities(Some(facility)));
            let margin = 16.0 + (size.0 - 1080.0).max(0.0) / 2.0;
            let elements = window.0.elements().into_iter();
            for element in elements.filter(|element| element.path.contains("/panel/content/")) {
                let [x, _, width, _] = element.rect;
                let right = x + width;
                assert!(right <= size.0 - margin + 0.5, "{size:?} {}", element.path);
            }
            assert!(window.has("totals"));
        }
    }
}
