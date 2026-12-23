# What the app does

Akycha's behaviour from the user's point of view, taken from its source at revision `eaed4637`. This is the specification for the port. Akycha was read, not run, while writing this.

## The model in one paragraph

A **recipe** runs on a **machine** and has items, each a **part** with a rate per minute and a role: ingredient, product or byproduct. A **facility** runs **processes**, each a recipe on some number of machines, with power shards and an amplified flag. A **transfer** moves a part between two facilities: one record, shown as an output of the source and an input of the destination. Missing inputs, excess outputs, machine counts and power are always computed, never stored.

Any reference can be empty: a recipe without a machine, an item without a part, a process without a recipe, a transfer without a part, source or destination. The UI shows an empty dropdown and the calculations skip it.

## Look

| Token | Value | Used for |
| --- | --- | --- |
| primary | `#FA9549` | Header bars, borders, derived headers, selected arrow |
| secondary | `#5F668C` | Hover and focus borders, hovered grid headers, facilities with something missing |
| page | `#101715` | Window background, button fill, text on orange |
| content | `#323232` | Main panel, field fill |
| raised | `#5D5D5D` | Selected row, pressed state, hovered dropdown option, hovered recipe link |
| text | `#E6E6E6` | Text |
| text-sub | `#BFBFBF` | Costs, notes, unselected arrow |
| good, bad | `#008000`, `#FF0000` | Generation and consumption in Statistics |

Square corners throughout. Text is 16 points, 24 in statistics, 20 in list headers. What can be clicked is in semibold capitals: 12 points, spaced 0.8 apart in tabs and 0.9 in large buttons. The symbols on small buttons are as heavy, with strokes of 2. Fields and rows are 32 high, grid headers 24, list headers and large buttons 30, the tab bar 32. Panel padding and the gap between panes are 16. Icons inside 32-point fields are 24, and in tabs 20.

`docs/reference/facilities-wide.png` shows the result. Where an image and this document disagree, this document wins.

### Shell

- A tab bar sits above one content panel. Their contents are centred and at most 1080 wide, while the panel's background and any message bars reach the window's edges.
- **On a Mac the tab bar is also the title bar.** The window's buttons are centred in its height, the tabs start clear of them, and dragging the bar moves the window, even by a tab, which isn't selected by that unless the window moved 4 points or less. The title isn't drawn, but still names the window elsewhere, as in the Window menu. In full screen the buttons go and the tabs move back. Elsewhere the system's own title bar is above the tab bar, in its dark style.
- Tabs, each with an icon: Facilities (the start page), Recipes, Parts, Machines, Statistics. The active tab has the panel's colour.
- The window title is `Alignak - Facilities`, or `Alignak - Facilities - Name` with a selection.
- **Clicking a tab shows that page with nothing selected**, even if it is the current page. That is how you deselect. Following a link to an item opens its page with it selected.
- **Back and forward** step through the pages and selections visited, with Alt+Left and Alt+Right (⌘[ and ⌘] on a Mac) and the mouse's back and forward buttons. Akycha got this from the browser. Skip anything since deleted. This page-based navigation is right for the port but may be redesigned later; see the end of `docs/port-plan.md`.

### Responsive layout

Akycha has one breakpoint: width at most 768 **and** at least as tall as it is wide.

| | Wide | Narrow |
| --- | --- | --- |
| Tabs | Icon and title, or icon only if they don't all fit | Icon only |
| List and detail | Side by side, 1 : 2 | Stacked, **detail above the list** |
| Nothing selected | List fills the width | The same |

Detail comes first so that a selection is visible without scrolling. `docs/reference/facilities-narrow.png` also narrows the grid columns and shortens the quantity headings to "Per minute" so that nothing overflows at 430 points. Akycha's tables did not do that.

## List and detail pages

Facilities, Recipes, Parts and Machines share this layout.

- The list is grouped by category under orange headers. Each header has a chevron and collapses its group. Collapsed groups are remembered between runs, per page and category.
- **Add** sits in the first header. With no items there is a single header reading "No items", with Add.
- Add creates an item with defaults, selects it, and leaves it to be edited in place.
- **Import**, beside Add on Recipes, Parts and Machines, asks for the folder that Satisfactory is installed in, then adds its parts, machines and recipes and corrects those already here. It can be repeated after the game is updated. A bar under the tabs says that it is running and then what it did, until the user goes to another page. `architecture.md` says exactly what it takes from the game and what it leaves alone.
- Clicking a row selects it. The selected row has the raised background and its arrow turns orange.
- Deleting the selected item leaves nothing selected.
- Changes save by themselves, 500 ms after the last one. There is no save button.

| | Default name | Category | Sorted by |
| --- | --- | --- | --- |
| Facility | New Facility | Editable, default "Facilities" | Category, name |
| Part | New Part | Editable, default "Standard Parts" | Category, name |
| Recipe | New Recipe | Its first product's category, else "Recipes" | Category, product name, recipe name |
| Machine | New Machine | Always "Machines" | Megawatts, name |

Everything else starts empty or at 0, with nothing amplified. A new process therefore has 0 machines, and a new item or transfer a rate of 0.

Compare text without regard to case, then break ties by ID so the order is stable. Categories are the exception: ones that differ only by case are separate groups, so break ties between categories by exact text before looking at names. Dropdown options are sorted the same way, without headers.

### Rows

All rows have two lines, with something at each corner. Where there is nothing to say, the corner is blank.

- **Part:** name, then `{amount} / min` on the right: how much all facilities make together, whatever they use of it. Below, its icon, with the machines that make it on the right.
- **Machine:** name, then its power on the right. Below, its icon, with `{count} in use` on the right, for all facilities, each process rounded up.
- **Recipe:** name, then the machine's power on the right, written as for a facility (blank without a machine). Below, ingredient icons, an arrow and product icons, with the machine's icon on the right.
- **Facility:** name, then power on the right. Below, input icons, an arrow and output icons, with notes on the right. If anything is missing the whole row has the secondary background, even when selected.

Icons are 32 points. Those in recipe and facility rows show the rate as a tooltip. Input icons scroll sideways past four.

**Which icons appear**

The cross is `Icon_Cross.png`. It stands in for any part or machine that has no icon of its own, and for the machine in a recipe row that has none.

- Recipe inputs: ingredients by part category, then name. With none, a single cross icon.
- Recipe outputs: products, then byproducts, each sorted that way. With no product, or one whose part is empty: only the machine's special output, else the cross, even if there are byproducts.
- In facility rows, parts appear in the order they are first met: transfers, then missing or excess amounts.
- Facility inputs: one icon per part, adding up transfers that have both a source and a part, plus missing amounts. With none, no icons and no arrow.
- Facility outputs: one icon per part, adding up transfers that have both a destination and a part, plus excess amounts, followed by a power icon if any process has that special output. With no parts at all: every special output, else the cross.

A half-filled transfer therefore counts towards the balance but adds no icon.

## Controls

- **Text and number fields** commit on Enter, when they lose focus, or when the user switches to another app. A number that isn't valid is discarded and the old value returns.
- **Numbers:** ignore spaces and commas, so `1,200` is 1200. Megawatts, shards and augmenters are whole numbers. Only megawatts may be negative. Infinity and NaN are never valid, though Rust parses both.
- **Dropdowns** show the chosen item, with an icon for parts, machines and recipes. A recipe's icon is the first of its output icons. A choice can be changed but not cleared.
- **Grids** are an orange header over rows of fields, with `+` in the header and `-` on each row. Hovering or focusing anything inside turns the header to the secondary colour. Computed grids have orange text on the panel colour, no buttons, and sit 4 points below the grid they explain. Other blocks are 24 apart.
- **Delete** asks in place: "Really?", Delete, Cancel. Selecting something else resets it.

## Pages

### Facility

1. **Name, Category, Notes** in one row.
2. **Process, Machines, Shards, amplified** (the header is the production amplifier icon). Machines accepts fractions; the fraction is one underclocked machine. If more than one recipe has this recipe's product as its product, `<` and `>` step through them in ID order, wrapping round.
3. **Input, Quantity (per minute), Source.** The part dropdown offers only the source's local parts, so it is empty until a source is chosen. The source dropdown offers every facility.
4. **Missing, Required (per minute)**, computed, only when something is missing.
5. **Output, Quantity (per minute), Destination.** The part dropdown offers this facility's local parts.
6. **Excess, Available (per minute)**, computed, only when there is any.
7. **One column per kind of machine, then Power Usage.** Columns are titled with the machine's plural, or its name if it has none. Counts round each process up to whole machines.
8. **Delete.**

A facility's *local parts* are the parts of its inputs plus the products and byproducts of its recipes. Removing a transfer removes it from both facilities.

### Recipe

1. **Name**, then **Machine**.
2. **Ingredient, Quantity**.
3. **Product, Quantity**. The first added is the product and later ones are byproducts. Removing the product promotes the first byproduct.
4. **Create Alternate** and **Delete**. Create Alternate adds and selects a recipe named `{name} (copy)` with the same machine and the same product part at a rate of 0. Ingredients are not copied.

### Part

A 128-point icon on the left; clicking it picks an image, scaled to fit within 128 × 128 and stored as PNG. Beside it, **Name** then **Category**, each a label bar over a field, 4 points apart so that both fit the icon's height, with Delete to the right of the last field, on its row. Below, 24 points apart, **Recipes** (those producing the part, as product or byproduct) and **Used In** (those consuming it), each hidden when empty. Each entry is a recipe row in the same order as the Recipes page, with the raised background on hover; clicking it goes to that recipe.

### Machine

The same layout: icon, **Name** and **Plural** side by side, **Power Usage (MW)** (a whole number; negative means a generator), **Special Output**, Delete, then **Recipes** using the machine.

Special outputs are things a machine makes that aren't parts: power, transport or coupons. Their icons are `ResIcon_Power.png`, `ResIcon_Transport.png` and `FICSIT_Coupon.png`.

### Statistics

At 24 points, each line a label on the left and an amount on the right:

1. Generation by facility category, green, then a rule and `+` total if there is any. A facility counts here if its total power is negative.
2. Consumption by category, red, then a rule and `-` total if there is more than one line. A facility counts here if its total power is positive.
3. **Alien Power Augmenters**, an editable count that is saved. Above zero, a rule and `+` the boost, or `0.0 MW` if nothing generates.
4. **Net** in italics: generation plus boost minus consumption, with `+` for a surplus and `-` for a deficit. Exactly zero is `0.0 MW` with no sign.

Categories are sorted by name, and their lines have no sign. One category can appear in both lists. With an empty plan only the augmenter line and Net appear.

## Calculations

**Balance**, per part, for one facility:

```
net = transfers in - transfers out
    - ingredient rate × runs
    + product and byproduct rate × runs × (2 if amplified else 1)

runs = machines + 0.5 × shards
```

Below zero is missing; above zero is excess. List them in the order the parts are first met: inputs, outputs, then processes.

**Power** of one process, 0 if there is no machine or no machines:

1. Whole machines run at 100%. A fraction adds one machine at that percentage.
2. Each shard adds 50 points, dealt in turn to the whole machines, or to the fractional one if it is alone.
3. Each machine uses `MW × (clock / 100) ^ 1.321928`, or `MW × clock / 100` if MW is negative.
4. Add them up, multiply by 4 if amplified, and round to one decimal place, halves to the even digit.

Facility power is the sum of its processes.

| MW | Machines | Shards | Amplified | Result |
| --- | --- | --- | --- | --- |
| 4 | 4.5 | 0 | no | 17.6 |
| 4 | 1 | 1 | no | 6.8 |
| 4 | 1 | 3 | no | 13.4 |
| 15 | 3 | 4 | no | 88.8 |
| 4 | 0.5 | 1 | no | 4.0 |
| 4 | 1 | 0 | yes | 16.0 |
| -75 | 1 | 1 | no | -112.5 |
| -75 | 2.5 | 0 | no | -187.5 |
| 4 | 0 | 2 | no | 0.0 |

**Power text:** nothing for 0, `137.6 MW` below 1000, `1.4 GW` from there. Round to one decimal place before comparing, so 999.96 is `1.0 GW`. In rows and facility editors, generation has a leading `+`.

**Augmenter boost:** 10% of all generation per augmenter, counting every generating process, including those in facilities that are net consumers.

## Deliberate differences

| Akycha | Alignak | Why |
| --- | --- | --- |
| Rounding error could flag a balanced facility as missing inputs | An amount that would display as 0 counts as balanced | Akycha's `f32` sums wrongly flagged 157 of 2,800 balanced cases in a replica |
| Quantities print raw floats | At most three decimal places, trailing zeros trimmed | Goes with the above |
| Deleting something still in use could fail with only a server log line (from reading the code) | It always works: references to it become empty | It is what the rest of Akycha's UI expects |
| Create Alternate fails if the recipe has no product | The button is disabled | |
| Dropdowns are plain lists | Dropdowns can be searched | Rune's `Combobox` does it, and recipe lists are long |
| The whole page scrolls | On wide windows the list and detail scroll separately | A selection far down the list no longer opens out of sight |
| Negative machines, shards and rates are accepted | They are rejected like any other bad number | They mean nothing, and corrupt the balance |
| Facilities using exactly no power are listed under consumption, with a blank amount | They are left out | |
| The arrow in a row is the same colour as the "missing" background, so it vanishes | It uses text-sub | |
| Special Output is typed as -1, -2 or -3 | A dropdown: None, Power, Transport, Coupons | The numbers were database sentinels |
| Password to edit, read-only otherwise | Always editable | It is a local app |
| Clicking another dropdown while one is open switches to it | The first click only closes the open one | It is how Rune's popups work, and macOS menus |
| Focused buttons, tabs and list rows have tinted text | They have a border in the secondary colour | The same signal as fields and dropdowns |
| Escape does nothing in a text field | It restores the old value | Expected on a desktop |
| Choosing a file that isn't a picture isn't handled (from reading the code) | A red bar under the icon says why, until the next attempt or selection. PNG, JPEG, WebP, GIF and BMP work | |
| Row inputs past four have a scroll bar | They fade out at the edge | A scroll bar would cover the icons |
| Delete's question covers part of the field beside it | It takes the field's place in a narrow window, and shortens it in a wide one | There isn't room for both |
| The label bar over a field ignores what is below it unless that is a single input | It lights up like a grid header | One rule for both |
| Every kind of machine is a column in one row, however many there are | The columns wrap onto more lines | They would overflow a narrow window |
| The panel stops at 1080 wide, with the page colour on either side | Its background fills the window; only its contents stop at 1080 | It looked like a drawing fault in a desktop window |
| Tabs are above the page, always in line with it | On a Mac they are in the title bar, moved right when the window's buttons are in the way | It saves a title bar |
| The tab bar is 40 high, with titles in the 24-point text, and buttons have 20-point text | The bar is 32 high, and both have smaller text in semibold capitals | It suits a desktop better, and 32 is the height of a Mac's title bar, below which a tab wouldn't drag the window |
| A recipe's power is `15MW`, unlike a facility's, and `-75MW` for a generator | It is written as a facility's is: `15.0 MW` and `+75.0 MW` | One style for all power |
| Part and machine rows have a large icon and name, and nothing else | They have two lines like the others, with power or the amount made, and what makes a part or how many of a machine are in use | Switching tabs changed the size of everything, and these are worth seeing |
| Everything is typed in by hand | Parts, machines and recipes can be imported from the game | It is hundreds of records |

Known and left alone: amplification is all or nothing, though the game [boosts output by 25% to 100%](https://satisfactory.wiki.gg/wiki/Production_Amplifier) depending on how many slots are filled.
