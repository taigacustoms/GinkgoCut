//! Names and Numbers: team shirts and jerseys from one design. Select the
//! design of one shirt with a text `NAME` and a text `00` (or `#`), paste
//! the list (one player a line: name, number, size), and GinkgoCut makes
//! one copy for each player with the name and number in it, in rows on the
//! vinyl. The copies take the place of the design; one Undo takes them
//! back.

use cut_geom::{Point, Transform};
use cut_model::{Object, ObjectKind};
use eframe::egui::{self, RichText};
use egui_phosphor::regular as ph;

use crate::state::AppState;

/// One player of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Player {
    pub name: String,
    pub number: String,
    pub size: String,
}

/// The players of a pasted list: one a line, the fields split by commas,
/// tabs or semicolons (a column copied from a spreadsheet works). A line
/// with only a number has no name. Empty lines are skipped.
pub fn parse_roster(text: &str) -> Vec<Player> {
    let mut out = Vec::new();
    for line in text.lines() {
        let fields: Vec<&str> = line.split([',', '\t', ';']).map(str::trim).collect();
        if fields.iter().all(|f| f.is_empty()) {
            continue;
        }
        let (name, number) = match fields.as_slice() {
            [one] if one.chars().all(|c| c.is_ascii_digit()) => (String::new(), one.to_string()),
            [one] => (one.to_string(), String::new()),
            [n, num, ..] => (n.to_string(), num.to_string()),
            [] => continue,
        };
        out.push(Player {
            name,
            number,
            size: fields.get(2).map(|s| s.to_string()).unwrap_or_default(),
        });
    }
    out
}

/// What a text of the template is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Name,
    Number,
}

/// `NAME` is the name; `00`, `0`, `#` or `##` is the number (case and
/// spaces do not matter).
pub fn slot_of(text: &str) -> Option<Slot> {
    match text.trim().to_uppercase().as_str() {
        "NAME" => Some(Slot::Name),
        "00" | "0" | "#" | "##" => Some(Slot::Number),
        _ => None,
    }
}

/// The places of `n` copies of a `w` × `h` design, in rows from
/// `start` that do not go past `right` (at least one in a row).
pub fn layout(n: usize, w: f64, h: f64, gap: f64, start: Point, right: f64) -> Vec<Point> {
    let across = (((right - start.x + gap) / (w + gap)).floor() as usize).max(1);
    (0..n)
        .map(|i| {
            let (row, col) = (i / across, i % across);
            Point::new(start.x + col as f64 * (w + gap), start.y + row as f64 * (h + gap))
        })
        .collect()
}

/// Makes the copies for `players` from the selection. Returns how many.
pub fn make(st: &mut AppState, players: &[Player], gap_mm: f64) -> Result<usize, String> {
    if players.is_empty() {
        return Err("The list is empty: one player a line (name, number).".into());
    }
    let template: Vec<Object> = st.selected().into_iter().cloned().collect();
    if template.is_empty() {
        return Err("Select the design of one shirt first.".into());
    }
    let slots: Vec<Option<Slot>> = template
        .iter()
        .map(|o| match &o.kind {
            ObjectKind::Text(s) => slot_of(&s.text),
            ObjectKind::Shape => None,
        })
        .collect();
    if slots.iter().all(Option::is_none) {
        return Err("The selection needs a text NAME or 00 (or #): those become the name and number.".into());
    }
    let Some(template_box) = template.iter().filter_map(Object::bbox).reduce(|a, b| a.union(b)) else {
        return Err("The selection is empty.".into());
    };

    // Each shirt where the template is (the fonts are read here, out of
    // the edit). A name is wider or narrower than NAME, so the shirts are
    // measured after they are made.
    let mut shirts: Vec<Vec<Object>> = Vec::new();
    for p in players {
        let mut shirt = Vec::new();
        for (o, slot) in template.iter().zip(&slots) {
            let mut c = o.clone();
            if let (Some(slot), ObjectKind::Text(spec)) = (slot, &mut c.kind) {
                let value = match slot {
                    Slot::Name => p.name.trim(),
                    Slot::Number => p.number.trim(),
                };
                if value.is_empty() {
                    continue;
                }
                let old_center = o.bbox().map(|b| b.center().x);
                spec.text = value.to_string();
                let spec2 = spec.clone();
                let outline = st
                    .text_outline(&spec2)
                    .ok_or_else(|| format!("The font of \"{value}\" cannot be read."))?;
                c.path = outline.transformed(&spec2.placement);
                c.name = value.to_string();
                // The text stays centered where the template had it.
                if let (Some(old), Some(new)) = (old_center, c.bbox().map(|b| b.center().x)) {
                    c.transform(&Transform::translate(old - new, 0.0));
                }
            }
            shirt.push(c);
        }
        shirts.push(shirt);
    }
    // The box that holds every shirt (they share the place of the
    // template), so no two shirts overlap in the rows.
    let cell = shirts
        .iter()
        .flatten()
        .filter_map(Object::bbox)
        .fold(template_box, |a, b| a.union(b));
    let area = st.design().media.cut_area();
    let start = Point::new(cell.min.x.max(area.min.x), cell.min.y);
    let places = layout(players.len(), cell.width(), cell.height(), gap_mm, start, area.max.x);
    let mut copies: Vec<Object> = Vec::new();
    for (shirt, place) in shirts.into_iter().zip(&places) {
        let shift = Transform::translate(place.x - cell.min.x, place.y - cell.min.y);
        for mut c in shirt {
            c.transform(&shift);
            copies.push(c);
        }
    }
    let ids: Vec<_> = template.iter().map(|o| o.id).collect();
    let n = players.len();
    let new_ids = st.doc.edit("Names and Numbers", |d| {
        d.objects.retain(|o| !ids.contains(&o.id));
        let mut new_ids = Vec::new();
        for mut c in copies {
            c.id = d.new_id();
            new_ids.push(c.id);
            d.objects.push(c);
        }
        new_ids
    });
    st.selection = new_ids;
    Ok(n)
}

/// The Names and Numbers window.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if !st.windows.names {
        return;
    }
    let mut open = true;
    let mut go = false;
    crate::windows::docked_window(
        ctx,
        st,
        format!("{}  Names and Numbers", ph::T_SHIRT),
        "names_window",
        &mut open,
    )
    .show(ctx, |ui| {
        ui.set_width(320.0);
        ui.label(
            RichText::new("Select the design of one shirt with a text NAME and a text 00 (or #). Then one player a line: name, number, size.")
                .small()
                .weak(),
        );
        ui.add(
            egui::TextEdit::multiline(&mut st.names_text)
                .desired_rows(10)
                .desired_width(f32::INFINITY)
                .hint_text("SMITH, 12, L\nGARCIA, 7, M\nLEE, 23, XL"),
        );
        let players = parse_roster(&st.names_text);
        ui.label(format!("{} player(s).", players.len()));
        let ready = !players.is_empty() && !st.selection.is_empty();
        if ui
            .add_enabled(ready, egui::Button::new(format!("{}  Make {} Shirts", ph::COPY, players.len())))
            .on_hover_text("One copy for each player, in rows on the vinyl, in place of the selection (one Undo takes it back).")
            .clicked()
        {
            go = true;
        }
    });
    if go {
        let players = parse_roster(&st.names_text);
        st.message = match make(st, &players, 12.7) {
            Ok(n) => format!("{n} shirts are made: Nest packs them tighter if you like."),
            Err(e) => e,
        };
    }
    if !open {
        st.windows.names = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_roster_from_text_or_a_spreadsheet() {
        let r = parse_roster("SMITH, 12, L\nGarcia\t7\tM\n\n  \n23\nLEE;5\nO'NEIL");
        assert_eq!(r.len(), 5);
        assert_eq!(
            r[0],
            Player {
                name: "SMITH".into(),
                number: "12".into(),
                size: "L".into()
            }
        );
        assert_eq!(
            (r[1].name.as_str(), r[1].number.as_str(), r[1].size.as_str()),
            ("Garcia", "7", "M")
        );
        assert_eq!((r[2].name.as_str(), r[2].number.as_str()), ("", "23"), "only a number");
        assert_eq!((r[3].name.as_str(), r[3].number.as_str()), ("LEE", "5"));
        assert_eq!((r[4].name.as_str(), r[4].number.as_str()), ("O'NEIL", ""));
    }

    #[test]
    fn slots_and_rows() {
        assert_eq!(slot_of(" name "), Some(Slot::Name));
        assert_eq!(slot_of("00"), Some(Slot::Number));
        assert_eq!(slot_of("#"), Some(Slot::Number));
        assert_eq!(slot_of("TEAM"), None);
        // 100 mm wide, 10 mm gap, from x = 0 to 330: 3 a row.
        let p = layout(7, 100.0, 50.0, 10.0, Point::new(0.0, 0.0), 330.0);
        assert_eq!(p[2], Point::new(220.0, 0.0));
        assert_eq!(p[3], Point::new(0.0, 60.0));
        assert_eq!(p[6], Point::new(0.0, 120.0));
        // Wider than the media: still one a row.
        let p = layout(2, 500.0, 50.0, 10.0, Point::new(0.0, 0.0), 300.0);
        assert_eq!(p[1], Point::new(0.0, 60.0));
    }

    fn text_of(o: &Object) -> String {
        match &o.kind {
            ObjectKind::Text(s) => s.text.clone(),
            ObjectKind::Shape => String::new(),
        }
    }

    /// A shirt with NAME over 00, three players (one with no name): one
    /// copy each, centered texts, in one Undo step.
    #[test]
    fn team_shirts_from_one_design() {
        let font = std::path::Path::new(&std::env::var("WINDIR").unwrap_or_default()).join("Fonts/arial.ttf");
        if !font.exists() {
            eprintln!("no Arial; test skipped");
            return;
        }
        let mut st = AppState::new(crate::settings::Settings::default());
        st.text.font = font.to_string_lossy().into_owned();
        st.text.height_mm = 40.0;
        st.start_text_at(Point::new(20.0, 20.0));
        st.text.text = "NAME".into();
        st.finish_text(true);
        st.start_text_at(Point::new(40.0, 80.0));
        st.text.text = "00".into();
        st.finish_text(true);
        st.selection = st.design().objects.iter().map(|o| o.id).collect();
        let before = st.design().objects.clone();

        let players = parse_roster("SMITH, 12\nGARCIA, 7\n23");
        assert_eq!(make(&mut st, &players, 12.7).unwrap(), 3);
        let objs = &st.design().objects;
        assert_eq!(objs.len(), 5, "the third player has no name");
        let texts: Vec<String> = objs.iter().map(text_of).collect();
        assert_eq!(texts, ["SMITH", "12", "GARCIA", "7", "23"]);
        assert_eq!(st.selection.len(), 5);
        // Each name is centered over its number as NAME was over 00.
        let c = |o: &Object| o.bbox().unwrap().center().x;
        let shift = c(&before[0]) - c(&before[1]);
        assert!((c(&objs[0]) - c(&objs[1]) - shift).abs() < 0.5);
        assert!((c(&objs[2]) - c(&objs[3]) - shift).abs() < 0.5);
        // The shirts do not overlap: the next one is beside or below (a
        // 12 in roll takes one of these a row).
        let first = objs[0].bbox().unwrap().union(objs[1].bbox().unwrap());
        let second = objs[2].bbox().unwrap().union(objs[3].bbox().unwrap());
        assert!(
            second.min.x >= first.max.x - 0.01 || second.min.y >= first.max.y - 0.01,
            "{first:?} {second:?}"
        );
        assert!(
            second.max.x <= st.design().media.cut_area().max.x + 0.01,
            "on the vinyl"
        );
        // One Undo step brings the design of one shirt back.
        assert_eq!(st.doc.undo_name(), Some("Names and Numbers"));
        assert!(st.doc.undo());
        let texts: Vec<String> = st.design().objects.iter().map(text_of).collect();
        assert_eq!(texts, ["NAME", "00"]);

        // A selection with no NAME or 00 text says what to do.
        st.selection = vec![st.design().objects[0].id];
        st.doc.edit("test", |d| d.objects[0].kind = ObjectKind::Shape);
        st.selection = vec![st.design().objects[0].id];
        let e = make(&mut st, &players, 12.7).unwrap_err();
        assert!(e.contains("NAME or 00"), "{e}");
    }
}
