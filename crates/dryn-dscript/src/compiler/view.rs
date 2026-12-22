// SPDX-License-Identifier: Zlib

//! Components: their first state, the widgets of their view and their event handlers.

use std::collections::HashSet;

use dryn_vm::{Constant, Function as Code, Instr, Property, Trigger, Widget};

use super::{
    Body, Effects, Header, Local, MethodInfo, Res, Role, Source, Tables, Ty, count, error,
    unsupported,
};
use crate::ast::{self, Block, Expr, ExprKind, Function, Pos, StmtKind, Visibility};

/// Widgets of the design (section 11 of `docs/render-spec.md`) that arrive later.
const LATER_WIDGETS: &[&str] = &[
    "Image",
    "Icon",
    "TextField",
    "TextArea",
    "Checkbox",
    "Switch",
    "Slider",
    "Radio",
    "Stack",
    "Scroll",
    "Spacer",
    "Box",
    "Grid",
    "Wrap",
    "List",
    "Spinner",
];

/// Properties of the design (sections 6 and 7 of `docs/render-spec.md`) that arrive later.
const LATER_PROPERTIES: &[&str] = &[
    "min_width",
    "max_width",
    "min_height",
    "max_height",
    "margin",
    "margin_start",
    "margin_end",
    "padding_start",
    "padding_end",
    "shrink",
    "mirror",
    "color",
    "radius",
    "style",
    "opacity",
];

/// What a property accepts.
enum Accepts {
    Number,
    Text,
    /// One of these names.
    Name(&'static [&'static str]),
}

fn property(widget: Widget, name: &str) -> Option<(Property, Accepts)> {
    let group = matches!(widget, Widget::Row | Widget::Column);
    Some(match name {
        "padding" => (Property::Padding, Accepts::Number),
        "width" => (Property::Width, Accepts::Number),
        "height" => (Property::Height, Accepts::Number),
        "grow" => (Property::Grow, Accepts::Number),
        "lang" if !group => (Property::Lang, Accepts::Text),
        "gap" if group => (Property::Gap, Accepts::Number),
        "align" if group => (
            Property::Align,
            Accepts::Name(&["start", "center", "end", "stretch"]),
        ),
        "justify" if group => (
            Property::Justify,
            Accepts::Name(&["start", "center", "end"]),
        ),
        _ => return None,
    })
}

impl<'a> Tables<'a> {
    /// Registers a function of a component. It is called by its name alone.
    pub(super) fn component_function(
        &mut self,
        id: usize,
        f: &'a Function,
        pos: Pos,
        sources: &mut Vec<Source<'a>>,
    ) -> Res<()> {
        if f.receiver.is_some() {
            return error(
                pos,
                "E0230",
                "a component does not use `self`",
                Some("write its functions without it"),
            );
        }
        if self.records[id].fields.iter().any(|x| x.name == f.name) {
            let message = format!("`{}` is already a state", f.name);
            return error(pos, "E0201", message, None);
        }
        let signature = self.signature(f, pos)?;
        let info = MethodInfo {
            index: sources.len() + 1,
            // What it changes is checked at the end, by `check_views`.
            mutates: false,
            public: f.vis != Visibility::Private,
        };
        if self.methods.insert((id, &f.name), info).is_some() {
            return error(pos, "E0201", format!("`{}` repeats", f.name), None);
        }
        self.signatures.push(signature);
        sources.push(Source {
            module: self.current,
            pos,
            name: format!("{}.{}", self.records[id].name, f.name),
            body: &f.body,
            public: info.public,
            drops: false,
            this: Some((id, true)),
            role: Role::Component,
        });
        Ok(())
    }

    /// The function that returns a component with its first state.
    pub(super) fn create_component(
        &mut self,
        mut b: Body,
        source: &Source<'a>,
        id: usize,
    ) -> Res<Code> {
        let pos = source.pos;
        let fields: Vec<(Ty, Option<&'a Expr>, bool)> = self.records[id]
            .fields
            .iter()
            .map(|f| (f.ty.clone(), f.default, f.prop))
            .collect();
        // The props arrive in the first registers.
        let start = Self::register(&mut b, pos, count(fields.len()))?;
        for (dst, (ty, value, prop)) in (start..).zip(&fields) {
            if let (Some(value), false) = (value, prop) {
                b.line = value.pos.line;
                let (src, _) = self.constant_expr(&mut b, value, Some(ty))?;
                b.emit(Instr::Move { dst, src });
            }
        }
        let dst = Self::register(&mut b, pos, 1)?;
        b.line = pos.line;
        b.emit(Instr::New {
            dst,
            start,
            count: count(fields.len()),
            class: self.records[id].class.unwrap_or_default(),
        });
        b.emit(Instr::Return { src: Some(dst) });
        let header = Header {
            params: count(fields.iter().filter(|(_, _, prop)| *prop).count()),
            ..Header::default()
        };
        Ok(b.finish(&source.name, source.module, header))
    }

    /// Building a view must not change the state it shows, not even through a function.
    pub(super) fn check_views(&mut self) -> Res<()> {
        let mut writers: HashSet<usize> = self
            .effects
            .iter()
            .filter(|(_, e)| e.writes)
            .map(|(index, _)| *index)
            .collect();
        loop {
            let more: Vec<usize> = self
                .effects
                .iter()
                .filter(|(index, e)| {
                    !writers.contains(index) && e.calls.iter().any(|(f, _)| writers.contains(f))
                })
                .map(|(index, _)| *index)
                .collect();
            if more.is_empty() {
                break;
            }
            writers.extend(more);
        }
        let mut views: Vec<(&usize, &Effects)> =
            self.effects.iter().filter(|(_, e)| e.view).collect();
        views.sort_by_key(|(index, _)| **index);
        for (_, view) in views {
            if let Some((_, pos)) = view.calls.iter().find(|(f, _)| writers.contains(f)) {
                self.current = view.module;
                return error(
                    *pos,
                    "E0406",
                    "a view cannot call a function that changes the state",
                    Some("call it from an event, such as `on click:`"),
                );
            }
        }
        Ok(())
    }

    pub(super) fn widget(
        &mut self,
        b: &mut Body,
        pos: Pos,
        name: &str,
        value: Option<&'a Expr>,
        properties: &'a [ast::Property],
        body: Option<&'a Block>,
    ) -> Res<()> {
        let widget = match name {
            "Text" => Widget::Text,
            "Button" => Widget::Button,
            "Row" => Widget::Row,
            "Column" => Widget::Column,
            _ if LATER_WIDGETS.contains(&name) => {
                return unsupported(pos, &format!("the widget `{name}`"));
            }
            _ => {
                if let Some((super::Item::Component(id), _)) = self.lookup(pos, name)? {
                    return self.child(b, pos, id, value, properties, body);
                }
                return error(pos, "E0401", format!("unknown widget `{name}`"), None);
            }
        };
        let group = matches!(widget, Widget::Row | Widget::Column);
        b.emit(Instr::Open { widget });
        match value {
            Some(value) if group => {
                let message = format!("`{name}` takes no text");
                return error(value.pos, "E0401", message, Some("put a `Text` inside"));
            }
            Some(value) => self.text_property(b, value, Property::Value)?,
            None if group => {}
            None => {
                let message = format!("`{name}` needs a text");
                return error(pos, "E0401", message, Some("write it after the name"));
            }
        }
        for (i, p) in properties.iter().enumerate() {
            if properties[..i].iter().any(|q| q.name == p.name) {
                return error(p.pos, "E0201", format!("`{}` repeats", p.name), None);
            }
            self.property(b, name, widget, p)?;
        }
        let mut events: Vec<&str> = Vec::new();
        let mark = b.next;
        for stmt in body.into_iter().flatten() {
            match &stmt.kind {
                StmtKind::On {
                    event,
                    binding,
                    body,
                } => {
                    if events.contains(&event.as_str()) {
                        let message = format!("`on {event}` repeats");
                        return error(stmt.pos, "E0201", message, None);
                    }
                    events.push(event);
                    if widget != Widget::Button || event != "click" {
                        let message = format!("`{name}` has no event `{event}` yet");
                        return error(stmt.pos, "E0402", message, None);
                    }
                    if binding.is_some() {
                        let message = "`on click` receives no value";
                        return error(stmt.pos, "E0402", message, None);
                    }
                    self.handler(b, stmt.pos, body)?;
                }
                _ if group => self.statement(b, stmt)?,
                _ => {
                    let message = format!("`{name}` cannot contain other widgets");
                    return error(stmt.pos, "E0401", message, None);
                }
            }
            b.next = mark;
        }
        b.emit(Instr::Close);
        Ok(())
    }

    /// A component used inside another. Its props are its only properties.
    fn child(
        &mut self,
        b: &mut Body,
        pos: Pos,
        id: usize,
        value: Option<&'a Expr>,
        properties: &'a [ast::Property],
        body: Option<&'a Block>,
    ) -> Res<()> {
        let record = &self.records[id];
        let (name, home) = (record.name.clone(), record.module);
        if let Some(value) = value {
            let message = format!("give `{name}` its values by name");
            return error(value.pos, "E0401", message, Some("write `name = value`"));
        }
        if body.is_some() {
            return unsupported(pos, "putting something inside a component");
        }
        let inside = b.self_type == Some(id);
        let wanted: Vec<(&str, Ty, Option<&'a Expr>, bool)> = record
            .fields
            .iter()
            .filter(|f| f.prop)
            .map(|f| (f.name, f.ty.clone(), f.default, f.public || inside))
            .collect();
        let component = record.component.unwrap_or_default();
        let given: Vec<(Option<&str>, &'a Expr)> = properties
            .iter()
            .map(|p| (Some(p.name.as_str()), &p.value))
            .collect();
        let args = self.arguments(b, pos, &name, home, &given, &wanted)?;
        b.line = pos.line;
        b.emit(Instr::Child {
            component,
            args,
            count: count(wanted.len()),
        });
        Ok(())
    }

    fn text_property(&mut self, b: &mut Body, value: &'a Expr, property: Property) -> Res<()> {
        let (src, ty) = self.expr(b, value, Some(&Ty::Text))?;
        if ty != Ty::Text {
            return error(
                value.pos,
                "E0203",
                format!("expected Text, found {}", self.name_of(&ty)),
                Some("write it inside a text: `\"{value}\"`"),
            );
        }
        b.emit(Instr::Property { property, src });
        Ok(())
    }

    fn property(
        &mut self,
        b: &mut Body,
        name: &str,
        widget: Widget,
        p: &'a ast::Property,
    ) -> Res<()> {
        let Some((property, accepts)) = property(widget, &p.name) else {
            if LATER_PROPERTIES.contains(&p.name.as_str()) {
                return unsupported(p.pos, &format!("the property `{}`", p.name));
            }
            let message = format!("`{name}` has no property `{}`", p.name);
            return error(p.pos, "E0401", message, None);
        };
        let word = match &p.value.kind {
            ExprKind::Name(word) => Some(word.as_str()),
            _ => None,
        };
        match accepts {
            Accepts::Text => return self.text_property(b, &p.value, property),
            Accepts::Name(names) => {
                let Some(word) = word.filter(|w| names.contains(w)) else {
                    if matches!(word, Some("between" | "around")) {
                        return unsupported(p.value.pos, "this placement");
                    }
                    let message = format!("`{}` takes one of: {}", p.name, names.join(", "));
                    return error(p.value.pos, "E0401", message, None);
                };
                let src = self.constant(b, p.pos, Constant::Text(word.to_owned()))?;
                b.emit(Instr::Property { property, src });
            }
            Accepts::Number => {
                if matches!(word, Some("fill" | "fit"))
                    && matches!(property, Property::Width | Property::Height)
                {
                    return unsupported(p.value.pos, "`fill` and `fit`");
                }
                let (src, ty) = self.expr(b, &p.value, None)?;
                if !matches!(ty, Ty::Int | Ty::Float) {
                    let message = format!("expected a number, found {}", self.name_of(&ty));
                    return error(p.value.pos, "E0203", message, None);
                }
                b.emit(Instr::Property { property, src });
            }
        }
        Ok(())
    }

    /// Compiles what an event does as a function of its own. It receives the component and a
    /// copy of the variables of the view around it, such as those of a `for`.
    fn handler(&mut self, b: &mut Body, pos: Pos, body: &'a Block) -> Res<()> {
        let mut captured: Vec<(String, Local)> = Vec::new();
        for (name, local) in b.scopes.iter().rev().flatten() {
            if !captured.iter().any(|(n, _)| n == name) {
                captured.push((name.clone(), local.clone()));
            }
        }
        captured.sort_by_key(|(_, local)| local.reg);
        let argc = count(captured.len() + 1);
        let first = Self::register(b, pos, argc)?;
        b.emit(Instr::Move { dst: first, src: 0 });
        for (dst, (_, local)) in (first + 1..).zip(&captured) {
            let src = local.reg;
            b.emit(Instr::Move { dst, src });
        }
        b.emit(Instr::Handler {
            event: Trigger::Click,
            func: count(self.first_handler + self.handlers.len()),
            args: first,
            argc,
        });

        let mut inner = Body::new(Ty::Unit);
        inner.line = pos.line;
        inner.component = true;
        inner.self_type = b.self_type;
        inner.self_mutable = true;
        Self::register(&mut inner, pos, argc)?;
        for (reg, (name, local)) in (1..).zip(captured) {
            let local = Local {
                reg,
                mutable: false,
                ..local
            };
            inner.scopes[0].insert(name, local);
        }
        inner.scopes.push(std::collections::HashMap::new());
        for stmt in body {
            self.statement(&mut inner, stmt)?;
        }
        inner.emit(Instr::Return { src: None });
        let header = Header {
            params: argc,
            public: false,
            method_of: b.self_type.map(count),
            drops: false,
        };
        self.handlers
            .push(inner.finish("on click", self.current, header));
        Ok(())
    }
}
