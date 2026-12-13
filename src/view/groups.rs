//! Present a flat list as submenus when the window is short.

use super::{Context, MenuItem, MenuState};
use std::collections::HashMap;

#[derive(Debug, Default)]
pub(super) struct Groups {
    pub(super) share: f32,
    eligible: bool,
    flat: Vec<MenuItem>,
}

impl Groups {
    pub(super) fn reset(&mut self, items: &[MenuItem]) {
        self.flat.clear();
        self.eligible = self.share > 0.0 && multiple_groups(items);
    }

    pub(super) fn refill(&mut self, state: &mut MenuState, items: Vec<MenuItem>) {
        let grouped = !self.flat.is_empty();
        let adaptive = self.share > 0.0 && state.items().iter().any(|item| item.group.is_some());
        self.reset(&items);
        if grouped && self.eligible {
            self.flat = items;
            state.regroup(submenus(&self.flat), true);
        } else if grouped || adaptive || self.eligible {
            state.regroup(items, false);
        } else {
            state.refill(items);
        }
    }

    pub(super) fn update(&mut self, context: &Context, state: &mut MenuState, step: f32) -> bool {
        if !self.eligible {
            return false;
        }
        let count = self.flat.len().max(state.items().len());
        let gap = context.style_of(context.theme()).spacing.item_spacing.y;
        let height = count as f32 * step - gap;
        let grouped = height > context.content_rect().height() * self.share;
        if grouped && self.flat.is_empty() {
            self.flat = state.items().to_vec();
            state.regroup(submenus(&self.flat), true);
        } else if !grouped && !self.flat.is_empty() {
            state.regroup(std::mem::take(&mut self.flat), false);
        } else {
            return false;
        }
        true
    }
}

fn multiple_groups(items: &[MenuItem]) -> bool {
    let mut ids = items
        .iter()
        .filter_map(|item| item.group.as_ref().map(|g| &g.0));
    ids.next().is_some_and(|first| ids.any(|id| id != first))
}

fn submenus(items: &[MenuItem]) -> Vec<MenuItem> {
    let mut positions = HashMap::new();
    let mut roots = Vec::new();
    for item in items {
        let Some((id, label)) = &item.group else {
            roots.push(item.clone());
            continue;
        };
        let index = *positions.entry(id).or_insert_with(|| {
            roots.push(MenuItem::new(id, label));
            roots.len() - 1
        });
        roots[index].children.push(item.clone());
    }
    for i in positions.into_values() {
        roots[i].detail = roots[i].children.len().to_string().into();
    }
    roots
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PlateMenu;
    use crate::view::plate_step;

    fn items() -> Vec<MenuItem> {
        vec![
            MenuItem::new("one", "One").group("odd", "Odd"),
            MenuItem::new("two", "Two").group("even", "Even"),
            MenuItem::new("three", "Three").group("odd", "Odd"),
        ]
    }

    fn show(menu: &mut PlateMenu, context: &Context, height: f32) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(640.0, height),
            )),
            ..Default::default()
        };
        let mut output = context.run_ui(input, |ui| {
            menu.show(ui.ctx());
        });
        output.textures_delta.clear();
    }

    #[test]
    fn exact_fit_and_resize_keep_the_selected_entry() {
        let context = Context::default();
        let mut menu = PlateMenu::new().auto_group(0.5);
        menu.open_at(items(), "three").unwrap();
        show(&mut menu, &context, 600.0);
        let height = 2.0
            * (3.0 * plate_step(&context)
                - context.style_of(context.theme()).spacing.item_spacing.y);
        show(&mut menu, &context, height);
        assert_eq!(menu.state.as_ref().unwrap().items(), items());
        show(&mut menu, &context, height - 1.0);
        assert_eq!(menu.level(), ["odd"]);
        let state = menu.state.as_mut().unwrap();
        assert_eq!(state.items()[0].detail, "2".to_string().into());
        assert_eq!(state.accept().as_deref(), Some("three"));
        show(&mut menu, &context, height + 1.0);
        assert!(menu.level().is_empty());
        assert_eq!(menu.selected(), Some(2));
    }

    #[test]
    fn refill_follows_ids_and_does_not_choose_a_replacement() {
        let context = Context::default();
        let mut menu = PlateMenu::new().auto_group(0.1);
        menu.open_at(items(), "three").unwrap();
        show(&mut menu, &context, 500.0);
        let mut new = items();
        new.swap(0, 1);
        menu.refill(new.clone()).unwrap();
        assert_eq!(menu.level(), ["odd"]);
        assert_eq!(
            menu.state.as_mut().unwrap().accept().as_deref(),
            Some("three")
        );
        new.pop();
        menu.refill(new).unwrap();
        assert_eq!(menu.selected(), None);
        assert_eq!(menu.state.as_mut().unwrap().accept(), None);
        menu.refill(vec![items().remove(1)]).unwrap();
        assert!(menu.level().is_empty());
        assert_eq!(menu.selected(), None);
    }

    #[test]
    fn search_follows_the_group_and_keeps_the_selected_hit_on_resize() {
        let context = Context::default();
        let mut menu = PlateMenu::new().auto_group(0.1);
        menu.open_at(items(), "three").unwrap();
        show(&mut menu, &context, 500.0);
        let state = menu.state.as_mut().unwrap();
        state.push_query("two");
        assert!(state.nothing_found());
        state.pop_query();
        assert_eq!(state.query(), "t");
        assert!(state.select_id("three"));
        assert!(!state.select_id("two"));
        assert_eq!(state.accept().as_deref(), Some("three"));
        show(&mut menu, &context, 1200.0);
        let state = menu.state.as_mut().unwrap();
        assert_eq!(state.query(), "t");
        assert!(state.rows().iter().any(|row| row.id == "two"));
        assert_eq!(state.accept().as_deref(), Some("three"));
        show(&mut menu, &context, 500.0);
        assert_eq!(menu.level(), ["odd"]);
        let state = menu.state.as_mut().unwrap();
        assert_eq!(state.query(), "t");
        assert!(!state.select_id("two"));
        assert_eq!(state.accept().as_deref(), Some("three"));
    }

    #[test]
    fn resizing_inside_a_group_keeps_the_last_hit_visible() {
        let context = Context::default();
        let mut menu = PlateMenu::new().auto_group(0.5);
        let mut entries: Vec<_> = (0..40)
            .map(|i| MenuItem::new(format!("id{i}"), format!("Item {i}")).group("many", "Many"))
            .collect();
        entries.push(MenuItem::new("other", "Other").group("few", "Few"));
        menu.open_at(entries, "id39").unwrap();
        show(&mut menu, &context, 700.0);
        let state = menu.state.as_mut().unwrap();
        state.push_query("Item");
        state.select_last();
        show(&mut menu, &context, 700.0);
        let shown = menu.shown;
        show(&mut menu, &context, 300.0);
        assert!(menu.shown < shown);
        assert_eq!(menu.selected(), Some(menu.first + menu.shown - 1));
        assert_eq!(
            menu.state.as_mut().unwrap().accept().as_deref(),
            Some("id39")
        );
    }
}
