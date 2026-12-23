//! Text and number fields, all sharing one draft.

use rune::{El, Key, KeyEvent, TextEdit, Tx, text_input};

use super::Ui;
use super::theme::{BODY, FIELD, INSET, style, theme};
use crate::app::App;
use crate::model::edit::{
    Edit, FacilityEdit, ItemEdit, MachineEdit, PartEdit, ProcessEdit, RecipeEdit, TransferEdit,
};
use crate::model::format::{parse_amount, parse_whole, quantity};
use crate::model::{FacilityId, ItemId, MachineId, PartId, Plan, ProcessId, RecipeId, TransferId};

/// Every text or number in the plan that can be typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldId {
    FacilityName(FacilityId),
    FacilityCategory(FacilityId),
    FacilityNotes(FacilityId),
    ProcessMachines(FacilityId, ProcessId),
    ProcessShards(FacilityId, ProcessId),
    /// Two fields for one rate. A facility that sends to itself shows both at once, and Rune can't
    /// focus either of two that share a draft.
    TransferRate(TransferId, End),
    RecipeName(RecipeId),
    ItemRate(RecipeId, ItemId),
    PartName(PartId),
    PartCategory(PartId),
    MachineName(MachineId),
    MachinePlural(MachineId),
    MachineMegawatts(MachineId),
    Augmenters,
}

/// Which end of a transfer a facility is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Input,
    Output,
}

impl FieldId {
    /// The text the plan gives this field: nothing if its record is gone.
    pub fn shown(self, plan: &Plan) -> String {
        self.lookup(plan).unwrap_or_default()
    }

    fn lookup(self, plan: &Plan) -> Option<String> {
        let process = |facility, id| plan.facilities.get(&facility)?.processes.get(&id);
        Some(match self {
            Self::FacilityName(id) => plan.facilities.get(&id)?.name.clone(),
            Self::FacilityCategory(id) => plan.facilities.get(&id)?.category.clone(),
            Self::FacilityNotes(id) => plan.facilities.get(&id)?.notes.clone(),
            Self::ProcessMachines(facility, id) => quantity(process(facility, id)?.machines),
            Self::ProcessShards(facility, id) => process(facility, id)?.shards.to_string(),
            Self::TransferRate(id, _) => quantity(plan.transfers.get(&id)?.rate),
            Self::RecipeName(id) => plan.recipes.get(&id)?.name.clone(),
            Self::ItemRate(recipe, id) => quantity(plan.recipes.get(&recipe)?.items.get(&id)?.rate),
            Self::PartName(id) => plan.parts.get(&id)?.name.clone(),
            Self::PartCategory(id) => plan.parts.get(&id)?.category.clone(),
            Self::MachineName(id) => plan.machines.get(&id)?.name.clone(),
            Self::MachinePlural(id) => plan.machines.get(&id)?.plural.clone(),
            Self::MachineMegawatts(id) => plan.machines.get(&id)?.megawatts.to_string(),
            Self::Augmenters => plan.augmenters.to_string(),
        })
    }

    /// The edit some text means, or `None` if it isn't a valid number.
    pub fn parse(self, text: &str) -> Option<Edit> {
        let name = || text.to_owned();
        Some(match self {
            Self::FacilityName(id) => Edit::Facility(id, FacilityEdit::Name(name())),
            Self::FacilityCategory(id) => Edit::Facility(id, FacilityEdit::Category(name())),
            Self::FacilityNotes(id) => Edit::Facility(id, FacilityEdit::Notes(name())),
            Self::ProcessMachines(facility, id) => {
                Edit::Process(facility, id, ProcessEdit::Machines(parse_amount(text)?))
            }
            Self::ProcessShards(facility, id) => {
                Edit::Process(facility, id, ProcessEdit::Shards(parse_whole(text)?))
            }
            Self::TransferRate(id, _) => {
                Edit::Transfer(id, TransferEdit::Rate(parse_amount(text)?))
            }
            Self::RecipeName(id) => Edit::Recipe(id, RecipeEdit::Name(name())),
            Self::ItemRate(recipe, id) => {
                Edit::Item(recipe, id, ItemEdit::Rate(parse_amount(text)?))
            }
            Self::PartName(id) => Edit::Part(id, PartEdit::Name(name())),
            Self::PartCategory(id) => Edit::Part(id, PartEdit::Category(name())),
            Self::MachineName(id) => Edit::Machine(id, MachineEdit::Name(name())),
            Self::MachinePlural(id) => Edit::Machine(id, MachineEdit::Plural(name())),
            Self::MachineMegawatts(id) => {
                Edit::Machine(id, MachineEdit::Megawatts(parse_whole(text)?))
            }
            Self::Augmenters => Edit::Augmenters(parse_whole(text)?),
        })
    }

    /// The key of the field on screen.
    pub fn key(self) -> String {
        format!("{self:?}")
    }

    fn label(self) -> &'static str {
        match self {
            Self::FacilityName(_)
            | Self::RecipeName(_)
            | Self::PartName(_)
            | Self::MachineName(_) => "Name",
            Self::FacilityCategory(_) | Self::PartCategory(_) => "Category",
            Self::FacilityNotes(_) => "Notes",
            Self::ProcessMachines(..) => "Machines",
            Self::ProcessShards(..) => "Shards",
            Self::TransferRate(..) | Self::ItemRate(..) => "Quantity per minute",
            Self::MachinePlural(_) => "Plural",
            Self::MachineMegawatts(_) => "Power usage in megawatts",
            Self::Augmenters => "Alien Power Augmenters",
        }
    }
}

/// The one field being edited, and what has been typed into it.
pub struct Draft {
    pub field: FieldId,
    pub edit: TextEdit,
    /// The text before any typing.
    original: String,
}

impl Draft {
    pub fn new(field: FieldId, plan: &Plan) -> Self {
        let original = field.shown(plan);
        Self {
            field,
            edit: TextEdit::new(original.as_str()),
            original,
        }
    }

    /// Rune takes focus from a field whose `TextEdit` is replaced, so this changes it in place.
    pub fn reset(&mut self, plan: &Plan) {
        self.original = self.field.shown(plan);
        self.edit.replace_text(self.original.as_str());
    }

    /// The edit that the typed text means, unless it is unchanged or means nothing.
    pub fn change(&self) -> Option<Edit> {
        let text = self.edit.text.trim();
        (text != self.original).then(|| self.field.parse(text))?
    }

    /// Rune tells a field's `TextEdit` that it lost focus only after the draft was committed, which
    /// starts another. That one must be ignored, because the plan may change without it.
    pub fn is_live(&self) -> bool {
        self.edit.focused || self.edit.text != self.original
    }
}

impl Ui<'_> {
    /// A field for any text or number in the plan. It fills the width it is given.
    pub fn field(&self, field: FieldId) -> El {
        self.field_sized(field, BODY)
    }

    pub fn field_sized(&self, field: FieldId, size: f32) -> El {
        let theme = theme();
        let font = style(size);
        let idle;
        let edit = match self.app.live_draft(field) {
            Some(draft) => &draft.edit,
            None => {
                idle = Draft::new(field, &self.app.plan).edit;
                &idle
            }
        };
        text_input(edit, font)
            .single_line()
            .key(field.key())
            .label(field.label())
            .select_all_on_focus(true)
            .w_full()
            .min_w(0.0)
            .h(FIELD)
            .px(INSET)
            .py((FIELD - font.line_px()) / 2.0)
            .color(theme.text)
            .caret(theme.text, theme.secondary)
            .fill(theme.content)
            .border(1.0, theme.primary)
            .hover_border(theme.secondary)
            .focus_ring(1.0, -1.0, theme.secondary)
            .focus_ring_always()
            .on_edit(move |app: &mut App| app.draft_mut(field))
            .on_submit(|app: &mut App, _: &mut Tx| app.submit_draft())
            .on_input_key(|app: &mut App, event: &KeyEvent, _: &mut Tx| {
                let escape = event.key == Key::Escape;
                if escape {
                    app.reset_draft();
                }
                escape
            })
            .on_focus_change(move |app: &mut App, focused, _: &mut Tx| {
                app.focus_moved(field, focused);
            })
            .on_focus_lost(move |app: &mut App, _: &mut Tx| app.focus_lost(field))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::main::*;
    use crate::fixtures::{item, process};

    const NAMES: [FieldId; 8] = [
        FieldId::FacilityName(FRAME_WORKS),
        FieldId::FacilityCategory(FRAME_WORKS),
        FieldId::FacilityNotes(FRAME_WORKS),
        FieldId::RecipeName(MAKE_SCREWS),
        FieldId::PartName(SCREWS),
        FieldId::PartCategory(SCREWS),
        FieldId::MachineName(SMELTER),
        FieldId::MachinePlural(SMELTER),
    ];

    fn numbers() -> [FieldId; 6] {
        [
            FieldId::ProcessMachines(FRAME_WORKS, process(FRAME_WORKS, 1)),
            FieldId::ProcessShards(FRAME_WORKS, process(FRAME_WORKS, 1)),
            FieldId::TransferRate(FRAMES_TO_DEPOT, End::Input),
            FieldId::ItemRate(MAKE_SCREWS, item(MAKE_SCREWS, 1)),
            FieldId::MachineMegawatts(SMELTER),
            FieldId::Augmenters,
        ]
    }

    #[test]
    fn a_field_shows_what_was_typed_into_it() {
        let mut plan = plan();
        for field in NAMES.into_iter().chain(numbers()) {
            assert_ne!(field.shown(&plan), "7", "{field:?}");
            let changes = plan.apply(field.parse("7").unwrap()).unwrap();
            assert_eq!(changes.iter().count(), 1, "{field:?}");
            assert_eq!(field.shown(&plan), "7", "{field:?}");
        }
    }

    #[test]
    fn numbers_reject_what_they_cannot_hold() {
        for field in numbers() {
            for text in ["", "x", "1.2.3", "NaN", "inf"] {
                assert_eq!(field.parse(text), None, "{field:?} {text}");
            }
            let fraction = matches!(
                field,
                FieldId::ProcessMachines(..) | FieldId::TransferRate(..) | FieldId::ItemRate(..)
            );
            assert_eq!(field.parse("4.5").is_some(), fraction, "{field:?}");
            let negative = matches!(field, FieldId::MachineMegawatts(_));
            assert_eq!(field.parse("-4").is_some(), negative, "{field:?}");
        }
    }

    #[test]
    fn a_field_of_something_deleted_is_blank() {
        for field in NAMES.into_iter().chain(numbers()) {
            let shown = field.shown(&Plan::default());
            assert!(shown.is_empty() || field == FieldId::Augmenters);
        }
    }

    #[test]
    fn unchanged_text_is_no_edit_even_when_the_plan_is_more_precise() {
        let field = FieldId::TransferRate(FRAMES_TO_DEPOT, End::Input);
        let mut plan = plan();
        plan.apply(Edit::Transfer(
            FRAMES_TO_DEPOT,
            TransferEdit::Rate(100.0 / 3.0),
        ))
        .unwrap();
        let mut draft = Draft::new(field, &plan);
        assert_eq!(draft.edit.text, "33.333");
        assert_eq!(draft.change(), None);
        draft.edit.replace_text("33.3");
        assert_eq!(draft.change(), field.parse("33.3"));
    }
}
