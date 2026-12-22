//! Static look-and-feel reference for the facilities page: Akycha's colours, metrics, labels and
//! responsive layout, drawn in Rune. The data is the main fixture in docs/port-plan.md. Nothing is wired up and the data is hard-coded. Copy the
//! styling from here, not the structure. Part icons are lettered stand-ins.
use rune::color::hex;
use rune::tok::TextStyle;
use rune::{App, AppSpec, Color, Cx, El, GridTrack, Image, ImageCache, ScrollSpec, SurfaceFit, Waker, col, el, row, text};
use rune_kit::{Kit, PaletteSeed};

const ASSETS: &str = "assets/";

struct State {
    cache: Option<ImageCache>,
    icons: Vec<(&'static str, Image)>,
}

struct Look {
    orange: Color,
    steel: Color,
    page: Color,
    content: Color,
    raised: Color,
    light: Color,
    sub: Color,
    dark: Color,
    kit: Kit,
}

fn c(s: &str) -> Color { hex(s).unwrap() }

fn look() -> Look {
    // Akycha's app.css variables, unchanged.
    let (page, light, orange) = (c("#101715"), c("#e6e6e6"), c("#FA9549"));
    Look {
        orange,
        steel: c("#5F668C"),
        page,
        content: c("#323232"),
        raised: c("#5D5D5D"),
        light,
        sub: c("#bfbfbf"),
        dark: page,
        kit: Kit::from_palette(PaletteSeed { bg: page, fg: light, accent: orange }),
    }
}

fn ty(l: &Look, size: f32) -> TextStyle { TextStyle { size, line_height: 0.0, ..l.kit.ty.body } }

fn png(s: &State, name: &str, side: f32) -> El {
    let base = el().size(side, side);
    match s.icons.iter().find(|(n, _)| *n == name) {
        Some((_, img)) => base.pixels_fit(img.pixels(), SurfaceFit::Fit),
        None => base,
    }
}

/// Stand-in for a part icon: we have no game art in the repo.
fn part(l: &Look, code: &str, hue: &str, side: f32) -> El {
    row().size(side, side).center().radius(4.0).fill(c(hue)).child(text(code).font(ty(l, side * 0.38)).color(Color::WHITE))
}

const ROD: (&str, &str) = ("Ro", "#6f7f8f");
const PLATE: (&str, &str) = ("Pl", "#8b8f98");
const SCREW: (&str, &str) = ("Sc", "#7a6f5c");
const RIP: (&str, &str) = ("Re", "#4f7a8f");
const FRAME: (&str, &str) = ("Mf", "#a0643c");
const INGOT: (&str, &str) = ("In", "#93a0ad");
const ORE: (&str, &str) = ("Or", "#8a5a4a");

fn nav(s: &State, l: &Look, narrow: bool) -> El {
    let mut bar = row().w_full().h(40.0).center_y();
    for (i, name) in ["Facilities", "Recipes", "Parts", "Machines", "Statistics"].into_iter().enumerate() {
        let mut tab = row().key(format!("tab-{name}")).h(40.0).px(16.0).gap(4.0).center_y().hover_fill(l.content)
            .child(png(s, name, 32.0));
        if !narrow { tab = tab.child(text(name).font(ty(l, 24.0)).color(l.light)) }
        if i == 0 { tab = tab.fill(l.content) }
        bar = bar.child(tab);
    }
    bar
}

fn group(l: &Look, name: &str, add: bool) -> El {
    let mut h = row().w_full().h(30.0).fill(l.orange).center_y().justify_between()
        .child(row().px(8.0).gap(6.0).center_y()
            .child(text("▾").font(ty(l, 16.0)).color(l.dark))
            .child(text(name).font(ty(l, 20.0)).color(l.dark)));
    if add { h = h.child(button(l, "Add").h(30.0)) }
    h
}

fn button(l: &Look, label: &str) -> El {
    row().h(32.0).px(10.0).center_y().fill(l.page).border(1.0, l.orange).hover_fill(l.content).child(text(label).font(ty(l, 20.0)).color(l.light))
}

fn small_button(l: &Look, label: &str, w: f32) -> El {
    row().size(w, 24.0).center().fill(l.page).border(1.0, l.orange).hover_fill(l.content).child(text(label).font(ty(l, 16.0)).color(l.light))
}

struct Fac { name: &'static str, power: &'static str, notes: &'static str, ins: &'static [(&'static str, &'static str)], out: &'static [(&'static str, &'static str)], selected: bool, missing: bool }

fn fac_row(l: &Look, f: &Fac) -> El {
    let fill = if f.missing { l.steel } else if f.selected { l.raised } else { l.content };
    let mut flow = row().h(32.0).center_y();
    for (code, hue) in f.ins { flow = flow.child(part(l, code, hue, 32.0)) }
    if !f.ins.is_empty() { flow = flow.child(row().size(32.0, 32.0).center().child(text("➔").font(ty(l, 18.0)).color(if f.selected { l.orange } else { l.sub }))) }
    for (code, hue) in f.out { flow = flow.child(part(l, code, hue, 32.0)) }
    let line = |left: El, right: &str, h: f32| row().w_full().h(h).gap(8.0).justify_between().center_y().child(left).child(text(right).font(ty(l, 16.0)).color(l.sub).truncate());
    col().key(f.name).w_full().px(8.0).py(4.0).fill(fill).border_sides([0.0, 0.0, 2.0, 0.0], l.orange)
        .child(line(text(f.name).font(ty(l, 16.0)).color(l.light), f.power, 24.0))
        .child(line(flow, f.notes, 32.0))
}

fn boxed(l: &Look, child: El) -> El { row().h(32.0).min_w(0.0).px(8.0).gap(8.0).center_y().border(1.0, l.orange).hover_border(l.steel).child(child) }

enum V { Pick(Option<(&'static str, &'static str)>, &'static str), Num(&'static str), Check(bool), Alternates, Read(Option<(&'static str, &'static str)>, &'static str) }

fn cell(l: &Look, v: &V) -> El {
    let t = |s: &str| text(s).font(ty(l, 16.0)).color(l.light).truncate();
    let icon = |i: &Option<(&str, &str)>| i.map(|(code, hue)| part(l, code, hue, 24.0));
    match v {
        V::Pick(i, s) => {
            let mut inner = row().grow(1.0).min_w(0.0).gap(8.0).center_y();
            if let Some(i) = icon(i) { inner = inner.child(i) }
            boxed(l, inner.child(t(s))).child(text("▼").font(ty(l, 10.0)).color(l.sub))
        }
        V::Num(s) => boxed(l, t(s)),
        V::Check(on) => row().h(32.0).center_y().px(8.0).child(row().size(22.0, 22.0).center().border(1.0, l.orange).child(if *on { el().size(16.0, 16.0).fill(Color::WHITE) } else { el() })),
        V::Alternates => row().h(32.0).gap(4.0).center_y().child(small_button(l, "<", 20.0)).child(small_button(l, ">", 20.0)),
        V::Read(i, s) => {
            let mut inner = row().h(32.0).px(8.0).gap(8.0).center_y();
            if let Some(i) = icon(i) { inner = inner.child(i) }
            inner.child(t(s))
        }
    }
}

/// `Edit` rows can be added and removed, `Fixed` can't, `Derived` is computed and read-only.
#[derive(Clone, Copy, PartialEq)]
enum Kind { Edit, Fixed, Derived }

fn grid(s: &State, l: &Look, labels: &[&str], widths: &[f32], rows: &[Vec<V>], kind: Kind) -> El {
    let derived = kind == Kind::Derived;
    // `new(0.0, 1.0)` is `minmax(0, 1fr)`: `fr(1.0)` won't shrink below its content, so rows misalign.
    let tracks: Vec<GridTrack> = widths.iter().map(|w| if *w > 0.0 { GridTrack::fixed(*w) } else { GridTrack::new(0.0, 1.0) }).chain([GridTrack::fixed(28.0)]).collect();
    let (bg, fg) = if derived { (l.content, l.orange) } else { (l.orange, l.dark) };
    let mut head = el().w_full().h(24.0).fill(bg).items_center().gap(4.0).grid_columns(&tracks);
    for label in labels {
        head = head.child(match *label {
            "amplified" => row().px(8.0).child(png(s, "Production_amplifier", 24.0)),
            label => text(label).font(ty(l, 16.0)).color(fg).truncate().pl(if derived { 8.0 } else { 9.0 }),
        });
    }
    if kind == Kind::Edit { head = head.child(small_button(l, "+", 28.0)) }
    let mut out = col().w_full().gap(4.0).child(head);
    for r in rows {
        let mut line = el().w_full().gap(4.0).items_center().grid_columns(&tracks);
        for v in r { line = line.child(cell(l, v)) }
        if kind == Kind::Edit { line = line.child(small_button(l, "−", 28.0)) }
        out = out.child(line);
    }
    out
}

fn detail(s: &State, l: &Look, narrow: bool) -> El {
    use V::*;
    // A derived grid sits 4 points under the grid it explains; every other block is 24 apart.
    let pair = |a: El, b: El| col().w_full().gap(4.0).child(a).child(b);
    let (transfer, derived) = if narrow { ([0.0, 88.0, 116.0], [0.0, 208.0]) } else { ([0.0, 170.0, 150.0], [0.0, 324.0]) };
    let head = if narrow { [0.0, 0.0, 0.0] } else { [190.0, 150.0, 0.0] };
    let per_minute = |long: &'static str| if narrow { "Per minute" } else { long };
    col().key("detail").w_full().gap(24.0)
        .child(grid(s, l, &["Name", "Category", "Notes"], &head, &[vec![Num("Frame Works"), Num("Assembly"), Num("grid B4, by the lake")]], Kind::Fixed))
        .child(grid(s, l, &["Process", "Machines", "Shards", "amplified", ""], &[0.0, if narrow { 60.0 } else { 92.0 }, 64.0, 40.0, 46.0], &[
            vec![Pick(Some(FRAME), "Modular Frame"), Num("5"), Num("0"), Check(false), Alternates],
            vec![Pick(Some(RIP), "Reinforced Iron Plate"), Num("3"), Num("0"), Check(false), Alternates],
            vec![Pick(Some(SCREW), "Screws"), Num("4.5"), Num("0"), Check(false), Alternates],
        ], Kind::Edit))
        .child(pair(
            grid(s, l, &["Input", per_minute("Quantity (per minute)"), "Source"], &transfer, &[
                vec![Pick(Some(ROD), "Iron Rod"), Num("105"), Pick(None, "Rod Mill")],
                vec![Pick(Some(PLATE), "Iron Plate"), Num("60"), Pick(None, "Plate Mill")],
            ], Kind::Edit),
            grid(s, l, &["Missing", per_minute("Required (per minute)")], &derived, &[vec![Read(Some(PLATE), "Iron Plate"), Read(None, "30")]], Kind::Derived)))
        .child(pair(
            grid(s, l, &["Output", per_minute("Quantity (per minute)"), "Destination"], &transfer, &[vec![Pick(Some(FRAME), "Modular Frame"), Num("8"), Pick(None, "Depot")]], Kind::Edit),
            grid(s, l, &["Excess", per_minute("Available (per minute)")], &derived, &[vec![Read(Some(FRAME), "Modular Frame"), Read(None, "2")]], Kind::Derived)))
        .child(grid(s, l, &["Assemblers", "Constructors", "Power Usage"], &[130.0, 130.0, 0.0], &[vec![Read(None, "8"), Read(None, "5"), Read(None, "137.6 MW")]], Kind::Fixed))
        .child(row().w_full().justify_end().child(button(l, "Delete")))
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let l = look();
    // Akycha: `@media (max-width: 768px) and (orientation: portrait)`.
    let (w, h) = cx.window_size();
    let narrow = w <= 768.0 && h >= w;
    let fac = |name, power, notes, ins, out| Fac { name, power, notes, ins, out, selected: name == "Frame Works", missing: name == "Frame Works" };
    let list = col().key("list").w_full().border(2.0, l.orange)
        .child(group(&l, "Assembly", true))
        .child(fac_row(&l, &fac("Frame Works", "137.6 MW", "grid B4, by the lake", &[ROD, PLATE], &[FRAME])))
        .child(group(&l, "Basic parts", false))
        .child(fac_row(&l, &fac("Plate Mill", "12.0 MW", "", &[INGOT], &[PLATE])))
        .child(fac_row(&l, &fac("Rod Mill", "28.0 MW", "", &[INGOT], &[ROD])))
        .child(group(&l, "Raw materials", false))
        .child(fac_row(&l, &fac("Iron Mine", "15.8 MW", "", &[], &[ORE])))
        .child(fac_row(&l, &fac("Smelter", "25.6 MW", "", &[ORE], &[INGOT])))
        .child(group(&l, "Storage", false))
        .child(fac_row(&l, &fac("Depot", "", "", &[FRAME], &[FRAME])));
    // Wide: list 1/3, detail 2/3, each scrolling by itself. Narrow: detail ABOVE the list, one scroll.
    let detail = detail(s, &l, narrow);
    let scroll = |e: El| e.min_h(0.0).scroll(ScrollSpec::default());
    let body = if narrow {
        scroll(col().key("page").w_full().h_full().gap(16.0)).child(detail).child(list)
    } else {
        row().key("page").w_full().h_full().gap(16.0)
            .child(scroll(col().key("list-pane").grow(1.0).min_w(0.0).h_full()).child(list))
            .child(scroll(col().key("detail-pane").grow(2.0).min_w(0.0).h_full()).child(detail))
    };
    let shell = col().w_full().max_w(1080.0).h_full()
        .child(nav(s, &l, narrow))
        .child(col().key("main").w_full().grow(1.0).min_h(0.0).padding(16.0).fill(l.content).child(body));
    col().w_full().h_full().items_center().fill(l.page).child(shell)
}

fn setup(s: &mut State, waker: Waker) {
    let cache = ImageCache::new(waker);
    for n in ["Facilities", "Recipes", "Parts", "Machines", "Statistics", "Production_amplifier"] {
        if let Ok(bytes) = std::fs::read(format!("{ASSETS}{n}.png")) { s.icons.push((n, cache.load(bytes))) }
    }
    s.cache = Some(cache);
}

fn main() {
    let mut spec = AppSpec::new("Alignak mock", (1180.0, 860.0), || State { cache: None, icons: Vec::new() }, view);
    spec.setup = Some(setup);
    App::new(spec).run();
}
