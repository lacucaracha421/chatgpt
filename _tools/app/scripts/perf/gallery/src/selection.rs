//! Selection follows the loaded page order. The viewer may change focus
//! without replacing the checked items or the anchor of a Shift gesture.
use super::{Tile, Trial};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::{cell::Cell, rc::Rc};

fn update_marks(app: &Trial, checked: impl Fn(i32, bool) -> bool) {
    let marks = app.get_marks();
    let mut indices = Vec::new();
    for (index, old) in marks.iter().enumerate() {
        let new = checked(index as i32, old);
        if new != old {
            marks.set_row_data(index, new);
        }
        if new {
            indices.push(index as i32);
        }
    }
    app.set_marked_indices(ModelRc::from(Rc::new(VecModel::from(indices))));
}

fn tile_at(app: &Trial, index: i32) -> Option<Tile> {
    for day in app.get_days().iter() {
        let local = index - day.first;
        if local >= 0 && (local as usize) < day.tiles.row_count() {
            let mut tile = day.tiles.row_data(local as usize)?;
            tile.top += day.top;
            return Some(tile);
        }
    }
    None
}

fn vertical_neighbor(app: &Trial, direction: i32) -> Option<i32> {
    let from = tile_at(app, app.get_selected())?;
    let justified = app.get_justified();
    let mut best = (f32::INFINITY, f32::INFINITY);
    let mut target = None;
    for day in app.get_days().iter() {
        for (local, tile) in day.tiles.iter().enumerate() {
            let dy = (day.top + tile.top - from.top) * direction as f32;
            if dy <= 1. {
                continue;
            }
            // Justified rows choose the closest center in the adjacent row.
            // Masonry uses the PC gallery's stronger preference for a column.
            let dx = tile.left - from.left;
            let score = if justified {
                (dy, (dx + (tile.w - from.w) / 2.).abs())
            } else {
                (dy + 4. * dx.abs(), 0.)
            };
            if score < best {
                best = score;
                target = Some(day.first + local as i32);
            }
        }
    }
    target
}

fn reveal(app: &Trial, index: i32) {
    let Some(tile) = tile_at(app, index) else {
        return;
    };
    let offset = app.get_offset();
    let height = app.get_unobscured_height();
    // The grid places each day four pixels below its layout origin.
    let bottom = tile.top + tile.h + 4.;
    if tile.top < offset {
        app.invoke_scroll_to(app.get_shelf_span() + tile.top);
    } else if bottom > offset + height {
        let shelf = app.get_scroll_position().min(app.get_shelf_span());
        app.invoke_scroll_to(shelf + (bottom - height).min(tile.top));
    }
}

pub fn attach(app: &Trial) {
    let anchor = Rc::new(Cell::new(-1));
    let weak = app.as_weak();
    let start = anchor.clone();
    app.on_clear_selection(move || {
        let app = weak.unwrap();
        app.set_info_target(-1);
        start.set(-1);
        app.set_selected(-1);
        app.set_marked_indices(ModelRc::default());
        let marks = vec![false; app.get_total() as usize];
        app.set_marks(ModelRc::from(Rc::new(VecModel::from(marks))));
    });

    let weak = app.as_weak();
    let start = anchor.clone();
    app.on_choose(move |index, toggle, range| {
        let app = weak.unwrap();
        app.set_info_target(-1);
        if !(0..app.get_total()).contains(&index) {
            return;
        }
        if !range || start.get() < 0 {
            start.set(index);
        }
        app.set_selected(index);
        if range {
            let span = start.get().min(index)..=start.get().max(index);
            update_marks(&app, |i, old| span.contains(&i) || (toggle && old));
        } else if toggle {
            update_marks(&app, |i, old| old ^ (i == index));
        } else if app.get_marked_indices().row_count() > 0 {
            update_marks(&app, |_, _| false);
        }
    });

    let weak = app.as_weak();
    let start = anchor.clone();
    app.on_mark_extras(move |indices| {
        let app = weak.unwrap();
        let Some(first) = indices.row_data(0) else {
            return;
        };
        let ids: std::collections::HashSet<_> = indices.iter().collect();
        start.set(first);
        app.set_info_target(-1);
        app.set_selected(first);
        update_marks(&app, |i, _| ids.contains(&i));
        reveal(&app, first);
    });

    let weak = app.as_weak();
    let start = anchor.clone();
    app.on_select_page(move || {
        let app = weak.unwrap();
        app.set_info_target(-1);
        if app.get_total() > 0 {
            // Selecting the loaded range must not move focus off screen.
            if !tile_at(&app, app.get_selected()).is_some_and(|tile| {
                tile.top + tile.h > app.get_offset()
                    && tile.top < app.get_offset() + app.get_unobscured_height()
            }) {
                let first = super::layout::anchor(&app).map_or(0, |(index, _)| index as i32);
                app.set_selected(first);
                start.set(first);
            }
            update_marks(&app, |_, _| true);
        }
    });

    let weak = app.as_weak();
    app.on_move_focus(move |dx, dy, extend| {
        let app = weak.unwrap();
        app.set_info_target(-1);
        if app.get_total() == 0 {
            return;
        }
        let index = if dy == 0 {
            (app.get_selected().max(0) + dx).clamp(0, app.get_total() - 1)
        } else if let Some(index) = vertical_neighbor(&app, dy) {
            index
        } else {
            return;
        };
        if extend {
            app.invoke_choose(index, false, true);
        } else {
            anchor.set(index);
            app.set_selected(index);
            update_marks(&app, |i, _| i == index);
        }
        reveal(&app, index);
    });
}
