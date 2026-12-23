//! The Statistics page: the whole plan's power.

use rune::{Align, Color, El, col, el, row, text};

use super::Ui;
use super::field::FieldId;
use super::layout::scrolling;
use super::theme::{FIELD, LARGE, style, theme, words};
use super::widgets::blocks;
use crate::model::format::{power, surplus};
use crate::model::power::statistics;

pub fn view(ui: &Ui) -> El {
    let theme = theme();
    let statistics = statistics(&ui.app.plan);

    let generation = (!statistics.generation.is_empty()).then(|| {
        let total = format!("+{}", power(statistics.total_generation));
        by_category(&statistics.generation, theme.good, Some(total))
    });
    let consumption = (!statistics.consumption.is_empty()).then(|| {
        let total = || format!("-{}", power(statistics.total_consumption));
        let total = (statistics.consumption.len() > 1).then(total);
        by_category(&statistics.consumption, theme.bad, total)
    });
    let count = ui
        .field_sized(FieldId::Augmenters, LARGE)
        .w(100.0)
        .align(Align::End);
    let augmenters = block(
        // Too long for a narrow window, and with nothing below it to line up.
        [text("Alien Power Augmenters")
            .font(style(LARGE))
            .color(theme.text)
            .wrap()],
        [count],
        statistics.boost.map(surplus),
    );
    let net = block(
        [line("Net", theme.text).font(style(LARGE).italic())],
        [line(&surplus(statistics.net), theme.text)
            .font(style(LARGE).italic())
            // Italics lean out of their box, which would cut them off.
            .pr(3.0)],
        None,
    );

    let page = blocks(
        generation
            .into_iter()
            .chain(consumption)
            .chain([augmenters, net]),
    );
    scrolling("Statistics-page".into(), page)
}

fn by_category(lines: &[(&str, f64)], colour: Color, total: Option<String>) -> El {
    block(
        lines
            .iter()
            .map(|(category, _)| line(category, theme().text)),
        lines
            .iter()
            .map(|&(_, amount)| line(&power(amount), colour)),
        total,
    )
}

/// Labels on the left and amounts on the right, with any total under a rule as wide as they are.
fn block(
    labels: impl IntoIterator<Item = El>,
    amounts: impl IntoIterator<Item = El>,
    total: Option<String>,
) -> El {
    let theme = theme();
    let total = total.map(|total| {
        let rule = el().w_full().h(1.0).fill(theme.primary);
        [col().w_full().py(4.0).child(rule), line(&total, theme.text)]
    });
    row()
        .w_full()
        .items_start()
        .gap(16.0)
        .child(col().grow(1.0).min_w(0.0).children(labels))
        .child(
            col()
                .items_end()
                .children(amounts)
                .children(total.into_iter().flatten()),
        )
}

/// As high as a field, so that labels line up with the amounts beside them.
fn line(content: &str, colour: Color) -> El {
    words(content, LARGE, colour)
        .h(FIELD)
        .align_y(Align::Center)
}

#[cfg(test)]
mod tests {
    use rune::prefs::Prefs;

    use super::*;
    use crate::app::{App, Tab};
    use crate::fixtures::{generator, main};
    use crate::model::edit::{Edit, MachineEdit, Record};
    use crate::model::{FacilityId, Plan};
    use crate::ui::testing::{NARROW, WIDE, Window};

    fn open(plan: Plan, augmenters: u32) -> Window {
        let mut app = App::new(plan, Prefs::memory());
        app.edit(Edit::Augmenters(augmenters));
        app.go(Tab::Statistics.page());
        Window::show(app, WIDE)
    }

    /// The text on the page, in reading order.
    fn shown(window: &Window) -> Vec<String> {
        let mut texts: Vec<_> = window
            .0
            .elements()
            .into_iter()
            .filter(|element| element.path.contains("Statistics-page"))
            .filter_map(|element| Some((element.rect, element.text?)))
            .collect();
        texts.sort_by(|(a, _), (b, _)| (a[1], a[0]).partial_cmp(&(b[1], b[0])).unwrap());
        texts.into_iter().map(|(_, text)| text).collect()
    }

    fn without(mut plan: Plan, facilities: &[FacilityId]) -> Plan {
        for &id in facilities {
            plan.apply(Edit::Delete(Record::Facility(id))).unwrap();
        }
        plan
    }

    /// Assemblers that generate, so that Assembly does and two other categories don't.
    fn mixed() -> Plan {
        let mut plan = main::plan();
        let edit = Edit::Machine(main::ASSEMBLER, MachineEdit::Megawatts(-15));
        plan.apply(edit).unwrap();
        plan
    }

    #[test]
    fn every_combination_of_gains_costs_and_augmenters() {
        let one_cost = || {
            let others = [main::FRAME_WORKS, main::PLATE_MILL, main::ROD_MILL];
            without(main::plan(), &others)
        };
        let costs = ["Assembly", "137.6 MW", "Basic parts", "40.0 MW"];
        let costs = [&costs[..], &["Raw materials", "41.4 MW", "-219.0 MW"]].concat();
        let both = [
            "Assembly",
            "102.4 MW",
            "+102.4 MW",
            "Basic parts",
            "40.0 MW",
        ];
        let both = [&both[..], &["Raw materials", "41.4 MW", "-81.4 MW"]].concat();
        // The lines above the augmenters, then the boost from two, then Net without and with it.
        for (plan, lines, boost, net) in [
            (Plan::default(), vec![], "0.0 MW", ["0.0 MW", "0.0 MW"]),
            (
                one_cost(),
                vec!["Raw materials", "41.4 MW"],
                "0.0 MW",
                ["-41.4 MW", "-41.4 MW"],
            ),
            (main::plan(), costs, "0.0 MW", ["-219.0 MW", "-219.0 MW"]),
            (
                without(generator::plan(), &[generator::PUMP_HOUSE]),
                vec!["Power", "187.5 MW", "+187.5 MW"],
                "+37.5 MW",
                ["+187.5 MW", "+225.0 MW"],
            ),
            (
                generator::plan(),
                vec!["Power", "187.5 MW", "+187.5 MW", "Power", "25.0 MW"],
                "+52.5 MW",
                ["+162.5 MW", "+215.0 MW"],
            ),
            (mixed(), both, "+24.0 MW", ["+21.0 MW", "+45.0 MW"]),
        ] {
            let ending = ["Alien Power Augmenters", "0", "Net", net[0]];
            assert_eq!(
                shown(&open(plan.clone(), 0)),
                [&lines[..], &ending].concat()
            );
            let ending = ["Alien Power Augmenters", "2", boost, "Net", net[1]];
            assert_eq!(shown(&open(plan, 2)), [&lines[..], &ending].concat());
        }
    }

    #[test]
    fn typing_a_count_changes_the_boost() {
        let mut window = open(generator::plan(), 0);
        window.click_field(FieldId::Augmenters);
        window.retype("2");
        window.press(rune::Key::Enter);
        assert_eq!(window.app().plan.augmenters, 2);
        assert!(shown(&window).contains(&"+215.0 MW".into()));

        for bad in ["-1", "1.5", "lots"] {
            window.retype(bad);
            window.press(rune::Key::Enter);
            assert_eq!(window.app().plan.augmenters, 2, "{bad}");
        }
    }

    #[test]
    fn long_categories_leave_room_for_the_amounts() {
        let mut plan = main::plan();
        let name = "A category with a very long name that can't fit in a narrow window";
        let edit = crate::model::edit::FacilityEdit::Category(name.into());
        plan.apply(Edit::Facility(main::FRAME_WORKS, edit)).unwrap();
        let mut app = App::new(plan, Prefs::memory());
        app.go(Tab::Statistics.page());
        let window = Window::show(app, NARROW);
        let elements = window.0.elements();
        let is = |text: &str| elements.iter().find(|e| e.text.as_deref() == Some(text));
        let [x, _, width, _] = is("137.6 MW").unwrap().rect;
        assert!(x + width <= NARROW.0 - 16.0);
    }
}
