//! Working spike: every text field shares ONE draft and every dropdown shares ONE state.
//! Ran headlessly against Rune 7ee62db4: Tab, click-away, Enter, Escape, rejected input and
//! choosing from a filtered dropdown all behaved. `main` is the script that proved it.
use rune::{Cx, El, Env, Key, KeyEvent, Runtime, TextEdit, Tx, col, row, text_input};
use rune_kit::{Combobox, ComboboxOption, ComboboxState, Kit};

#[derive(Clone, Copy, PartialEq, Debug)]
enum FieldId { Name, Machines(usize) }
struct Draft { field: FieldId, edit: TextEdit }

struct State {
    name: String, machines: [f64; 2], recipe: [Option<usize>; 2], log: Vec<String>,
    draft: Option<Draft>,
    combo_open: Option<usize>, combo: ComboboxState,
}
const RECIPES: [&str; 4] = ["Iron Rod", "Iron Plate", "Screws", "Steel Screws"];

impl State {
    fn shown(&self, f: FieldId) -> String { match f { FieldId::Name => self.name.clone(), FieldId::Machines(i) => format!("{}", self.machines[i]) } }
    /// The lens: typing into a field that isn't the active draft makes it so.
    fn draft_mut(&mut self, f: FieldId) -> &mut TextEdit {
        if self.draft.as_ref().is_none_or(|d| d.field != f) {
            self.commit();
            self.draft = Some(Draft { field: f, edit: TextEdit::new(&self.shown(f)) });
        }
        &mut self.draft.as_mut().unwrap().edit
    }
    fn commit(&mut self) {
        let Some(d) = self.draft.take() else { return };
        let t = d.edit.text.trim().to_string();
        if t == self.shown(d.field) { return }
        match d.field {
            FieldId::Name => self.name = t.clone(),
            FieldId::Machines(i) => match t.parse() { Ok(v) => self.machines[i] = v, Err(_) => { self.log.push(format!("rejected {t:?}")); return } },
        }
        self.log.push(format!("{:?}={t}", d.field));
    }
}

fn field(s: &State, f: FieldId, key: &str, k: &Kit) -> El {
    let idle;
    let edit = match &s.draft { Some(d) if d.field == f => &d.edit, _ => { idle = TextEdit::new(&s.shown(f)); &idle } };
    text_input(edit, k.ty.body).key(key).h(32.0).w(200.0).px(8.0).border(1.0, k.c.border_strong).color(k.c.text_base)
        .on_edit(move |s: &mut State| s.draft_mut(f))
        .on_submit(|s: &mut State, _: &mut Tx| s.commit())
        .on_input_key(|s: &mut State, e: &KeyEvent, _| { if e.key == Key::Escape { s.draft = None; true } else { false } })
        .on_focus_change(|s: &mut State, on, _| if !on { s.commit() })
}

fn combo(s: &State, i: usize, k: &Kit, layer: &mut Vec<El>) -> El {
    let opts: Vec<_> = RECIPES.iter().enumerate().map(|(n, r)| ComboboxOption::new(n.to_string(), *r)).collect();
    let closed = ComboboxState::default();
    let st = if s.combo_open == Some(i) { &s.combo } else { &closed };
    let cur = s.recipe[i].map(|n| n.to_string());
    Combobox::new(format!("recipe-{i}"), st, &opts, move |s: &mut State| {
        if s.combo_open != Some(i) { s.combo_open = Some(i); s.combo = ComboboxState::default(); }
        &mut s.combo
    }).label("Recipe").current(cur.as_deref()).on_choose(move |s: &mut State, id, _| { s.recipe[i] = id.parse().ok(); s.log.push(format!("recipe{i}={id}")); })
      .build(k, layer)
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let k = Kit::neutral(true);
    let mut layer = Vec::new();
    let mut body = col().w_full().h_full().padding(16.0).gap(8.0).fill(k.c.page).child(field(s, FieldId::Name, "name", &k));
    for i in 0..2 { body = body.child(row().gap(8.0).child(combo(s, i, &k, &mut layer)).child(field(s, FieldId::Machines(i), &format!("machines-{i}"), &k))) }
    rune_kit::root(body, layer)
}

fn main() {
    let st = State { name: "Mill".into(), machines: [1.0, 2.0], recipe: [Some(0), None], log: vec![], draft: None, combo_open: None, combo: ComboboxState::default() };
    let mut rt = Runtime::new(st, view, (700.0, 500.0), Env::new(true, 1.0));
    rt.frame(0.0);
    let step = |rt: &mut Runtime<State>| for _ in 0..30 { rt.frame(1.0 / 60.0); };
    let press = |rt: &mut Runtime<State>, k: Key| { rt.key(KeyEvent::from(k)); rt.frame(1.0 / 60.0); };
    let typ = |rt: &mut Runtime<State>, t: &str| for c in t.chars() { rt.key(KeyEvent::from(Key::Text(c.to_string()))); rt.frame(1.0 / 60.0); };
    let show = |rt: &Runtime<State>, w: &str| println!("{w:34} name={:?} machines={:?} recipe={:?} draft={:?} log={:?}", rt.state.name, rt.state.machines, rt.state.recipe, rt.state.draft.as_ref().map(|d| (d.field, d.edit.text.clone())), rt.state.log);

    rt.click("name"); step(&mut rt); typ(&mut rt, "X"); show(&rt, "click name, type X");
    press(&mut rt, Key::Tab); step(&mut rt); show(&rt, "Tab (blur commits)");
    press(&mut rt, Key::Tab); step(&mut rt); typ(&mut rt, "5"); show(&rt, "Tab past combo to machines, type 5");
    press(&mut rt, Key::Enter); show(&rt, "Enter commits");
    typ(&mut rt, "zz"); press(&mut rt, Key::Escape); show(&rt, "type zz, Escape reverts");
    rt.click("machines-1"); step(&mut rt); typ(&mut rt, "q"); rt.click("name"); step(&mut rt); show(&rt, "bad number then click away");
    let keys = format!("{}", rt.accessibility_json()); println!("combobox role present: {}", keys.contains("combobox"));
    for key in ["recipe-1", "recipe-1-trigger", "recipe-1/trigger"] { if rt.find(key).is_some() { println!("trigger key: {key}"); rt.click(key); break } }
    step(&mut rt); println!("open for {:?}, is_open {}", rt.state.combo_open, rt.state.combo.is_open());
    typ(&mut rt, "ste"); step(&mut rt); press(&mut rt, Key::Enter); step(&mut rt); show(&rt, "combo 1: filter 'ste', Enter");
    println!("open after choose: {}", rt.state.combo.is_open());
}
