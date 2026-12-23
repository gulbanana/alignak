//! The Statistics page. A placeholder: the augmenter count only.

use rune::El;

use super::Ui;
use super::field::FieldId;
use super::layout::scrolling;
use super::theme::LARGE;

pub fn view(ui: &Ui) -> El {
    let count = ui.field_sized(FieldId::Augmenters, LARGE);
    let line = ui.labelled("augmenters", "Alien Power Augmenters", count);
    scrolling("Statistics-page".into(), line)
}
