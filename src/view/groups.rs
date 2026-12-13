//! Present a flat list as submenus when the window is short.

use super::{Context, MenuItem, MenuState, plate_step};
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
            state.regroup(submenus(&self.flat));
        } else if grouped || adaptive || self.eligible {
            state.regroup(items);
        } else {
            state.refill(items);
        }
    }

    pub(super) fn update(&mut self, context: &Context, state: &mut MenuState) -> bool {
        if !self.eligible {
            return false;
        }
        let count = self.flat.len().max(state.items().len());
        let gap = context.style_of(context.theme()).spacing.item_spacing.y;
        let height = count as f32 * plate_step(context) - gap;
        let grouped = height > context.content_rect().height() * self.share;
        if grouped && self.flat.is_empty() {
            self.flat = state.items().to_vec();
            state.regroup(submenus(&self.flat));
        } else if !grouped && !self.flat.is_empty() {
            state.regroup(std::mem::take(&mut self.flat));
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
}
