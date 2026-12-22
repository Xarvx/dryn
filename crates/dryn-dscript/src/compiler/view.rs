// SPDX-License-Identifier: Zlib

//! Components: their first state, the widgets of their view and their event handlers.

use std::collections::HashSet;

use dryn_vm::{Constant, Function as Code, Instr, Listener, Property, Reg, Trigger, Widget};

use super::{
    Body, Effects, Header, Local, MethodInfo, Res, Role, Source, Tables, Ty, count, error,
    unsupported,
};
use crate::ast::{
    self, Block, Expr, ExprKind, Function, Member, MemberKind, Pos, StmtKind, Visibility,
};
use crate::error::Diagnostic;

/// Widgets of the design (section 11 of `docs/render-spec.md`) that arrive later.
const LATER_WIDGETS: &[&str] = &[
    "Image", "Icon", "Checkbox", "Switch", "Slider", "Radio", "Spacer", "Grid", "Wrap", "List",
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
    Bool,
    Color,
    /// One of these names.
    Name(&'static [&'static str]),
}

/// Whether other widgets go inside.
fn is_group(widget: Widget) -> bool {
    matches!(
        widget,
        Widget::Row | Widget::Column | Widget::Stack | Widget::Box | Widget::Scroll
    )
}

fn property(widget: Widget, name: &str) -> Option<(Property, Accepts)> {
    let group = is_group(widget);
    let field = matches!(widget, Widget::TextField | Widget::TextArea);
    Some(match name {
        "fill" if group || widget == Widget::TextArea => (Property::Fill, Accepts::Bool),
        "value" if field => (Property::Value, Accepts::Text),
        "label" if field => (Property::Label, Accepts::Text),
        "placeholder" if field => (Property::Placeholder, Accepts::Text),
        "padding" => (Property::Padding, Accepts::Number),
        "width" => (Property::Width, Accepts::Number),
        "height" => (Property::Height, Accepts::Number),
        "grow" => (Property::Grow, Accepts::Number),
        "lang" if !group => (Property::Lang, Accepts::Text),
        "color" if widget == Widget::Box => (Property::Color, Accepts::Color),
        "radius" if widget == Widget::Box => (Property::Radius, Accepts::Number),
        "gap" if group && widget != Widget::Stack => (Property::Gap, Accepts::Number),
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

    /// Registers the events of a component, once its fields and functions are known.
    pub(super) fn component_events(
        &mut self,
        id: usize,
        members: &'a [Member],
        pos: Pos,
    ) -> Res<()> {
        let mut events: Vec<(&'a str, bool)> = Vec::new();
        for member in members {
            let MemberKind::Event { vis, name } = &member.kind else {
                continue;
            };
            if events.iter().any(|(e, _)| e == name)
                || self.records[id].fields.iter().any(|f| f.name == name)
                || self.methods.contains_key(&(id, name.as_str()))
            {
                return error(pos, "E0201", format!("`{name}` repeats"), None);
            }
            events.push((name, *vis != Visibility::Private));
        }
        if let Some(i) = self.records[id].component {
            self.components[i as usize].events = count(events.len());
        }
        self.records[id].events = events;
        Ok(())
    }

    /// `emit event`
    pub(super) fn emit_event(&mut self, b: &mut Body, pos: Pos, event: &str) -> Res<()> {
        let Some(id) = b.self_type.filter(|_| b.component) else {
            return error(
                pos,
                "E0410",
                "`emit` only works inside a component",
                Some("use it in a function or in an `on` of the component"),
            );
        };
        let record = &self.records[id];
        let Some(index) = record.events.iter().position(|(e, _)| *e == event) else {
            return error(
                pos,
                "E0402",
                format!("`{}` has no event `{event}`", record.name),
                Some("declare it in the component: `pub event name`"),
            );
        };
        b.writes = true;
        b.emit(Instr::Emit {
            event: count(index),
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
                    "a view cannot call a function that changes the state, emits an event or starts a task",
                    Some("call it from an event, such as `on click:`"),
                );
            }
        }
        Ok(())
    }

    fn warn_no_label(&mut self, pos: Pos, name: &str) {
        let warning = Diagnostic {
            code: "W0002",
            pos,
            message: format!("a screen reader cannot say what this `{name}` is for"),
            help: Some("add its name: `label = \"Name\"`"),
        };
        self.warnings.push((self.current, warning));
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
            "TextField" => Widget::TextField,
            "TextArea" => Widget::TextArea,
            "Row" => Widget::Row,
            "Column" => Widget::Column,
            "Stack" => Widget::Stack,
            "Box" => Widget::Box,
            "Scroll" => Widget::Scroll,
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
        let group = is_group(widget);
        b.emit(Instr::Open { widget });
        let field = matches!(widget, Widget::TextField | Widget::TextArea);
        match value {
            Some(value) if field => {
                let message = format!("`{name}` takes its text by name");
                return error(value.pos, "E0401", message, Some("write `value = text`"));
            }
            None if field && !properties.iter().any(|p| p.name == "value") => {
                let message = format!("`{name}` needs the text it edits");
                return error(pos, "E0401", message, Some("write `value = text`"));
            }
            Some(value) if group => {
                let message = format!("`{name}` takes no text");
                return error(value.pos, "E0401", message, Some("put a `Text` inside"));
            }
            Some(value) => self.text_property(b, value, Property::Value)?,
            None if group || field => {}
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
        if field && !properties.iter().any(|p| p.name == "label") {
            self.warn_no_label(pos, name);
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
                    let trigger = match (widget, event.as_str()) {
                        (Widget::Button, "click") => Trigger::Click,
                        (Widget::TextField | Widget::TextArea, "change") => Trigger::Change,
                        _ => {
                            let message = format!("`{name}` has no event `{event}` yet");
                            return error(stmt.pos, "E0402", message, None);
                        }
                    };
                    let gives = (trigger == Trigger::Change).then_some(Ty::Text);
                    if binding.is_some() && gives.is_none() {
                        let message = format!("`on {event}` receives no value");
                        return error(stmt.pos, "E0402", message, None);
                    }
                    let gives = gives.map(|ty| (binding.as_deref(), ty));
                    let (func, first, total) = self.handler(b, stmt.pos, event, gives, body)?;
                    b.emit(Instr::Handler {
                        event: trigger,
                        func,
                        args: first,
                        argc: total,
                    });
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

    /// A component used inside another. Its props are its only properties, and what goes
    /// inside it are the answers to its events.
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
        let mut listeners: Vec<Listener> = Vec::new();
        for stmt in body.into_iter().flatten() {
            let StmtKind::On {
                event,
                binding,
                body,
            } = &stmt.kind
            else {
                return unsupported(stmt.pos, "putting widgets inside a component");
            };
            let events = &self.records[id].events;
            let Some(index) = events.iter().position(|(e, _)| e == event) else {
                let message = format!("`{name}` has no event `{event}`");
                return error(stmt.pos, "E0402", message, None);
            };
            if !events[index].1 && !inside {
                let message = format!("`{event}` is private in `{name}`");
                return error(
                    stmt.pos,
                    "E0219",
                    message,
                    Some("declare it as `pub event`"),
                );
            }
            let index = count(index);
            if listeners.iter().any(|l| l.event == index) {
                let message = format!("`on {event}` repeats");
                return error(stmt.pos, "E0201", message, None);
            }
            if binding.is_some() {
                let message = format!("`on {event}` receives no value");
                return error(stmt.pos, "E0402", message, None);
            }
            // Its registers stay in use until the component is placed.
            let (func, first, total) = self.handler(b, stmt.pos, event, None, body)?;
            listeners.push(Listener {
                event: index,
                func,
                args: first,
                argc: total,
            });
        }
        b.line = pos.line;
        b.emit(Instr::Child {
            component,
            args,
            count: count(wanted.len()),
            listeners,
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
            Accepts::Bool => {
                let (src, ty) = self.expr(b, &p.value, Some(&Ty::Bool))?;
                if ty != Ty::Bool {
                    let message = format!("expected Bool, found {}", self.name_of(&ty));
                    return error(p.value.pos, "E0203", message, None);
                }
                b.emit(Instr::Property { property, src });
            }
            Accepts::Color => {
                let (src, ty) = self.expr(b, &p.value, Some(&Ty::Color))?;
                if ty != Ty::Color {
                    let message = format!("expected Color, found {}", self.name_of(&ty));
                    let help = Some("write it as `Color(\"#2563EB\")`");
                    return error(p.value.pos, "E0203", message, help);
                }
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
    /// copy of the variables of the view around it, such as those of a `for`, and then the
    /// value that the event `gives`, with the name it has there. Returns the function, and the
    /// first register and number of its arguments, without that value.
    fn handler(
        &mut self,
        b: &mut Body,
        pos: Pos,
        event: &str,
        gives: Option<(Option<&str>, Ty)>,
        body: &'a Block,
    ) -> Res<(u32, Reg, u32)> {
        let (first, argc, mut inner) = Self::capture(b, pos)?;
        inner.self_mutable = true;
        inner.scopes.push(std::collections::HashMap::new());
        let mut params = argc;
        if let Some((name, ty)) = gives {
            let reg = Self::register(&mut inner, pos, 1)?;
            params += 1;
            if let Some(name) = name {
                let local = Local {
                    ty,
                    reg,
                    mutable: false,
                };
                Self::declare(&mut inner, pos, name, local)?;
            }
        }
        for stmt in body {
            self.statement(&mut inner, stmt)?;
        }
        let func = self.add_inline(inner, params, &format!("on {event}"));
        Ok((func, first, argc))
    }

    /// `spawn`: a function of its own that runs as a task, once what is running ends. It gets a
    /// copy of the variables around it.
    pub(super) fn spawn(&mut self, b: &mut Body, pos: Pos, task: Task<'a>) -> Res<()> {
        let (first, argc, mut inner) = Self::capture(b, pos)?;
        inner.self_mutable = b.component
            || b.self_mutable
                && b.self_type
                    .is_some_and(|id| self.records[id].class.is_some());
        inner.is_async = true;
        inner.scopes.push(std::collections::HashMap::new());
        match task {
            Task::Block(body) => {
                for stmt in body {
                    self.statement(&mut inner, stmt)?;
                }
            }
            Task::Call(e) => {
                let ExprKind::Call(callee, given) = &e.kind else {
                    return error(
                        e.pos,
                        "E0501",
                        "`spawn` goes before a call",
                        Some("write `spawn call()`, or a block after `spawn:`"),
                    );
                };
                inner.awaited = true;
                let (_, _, pending) = self.call(&mut inner, e.pos, callee, given, true)?;
                if pending.is_some() {
                    return error(
                        e.pos,
                        "E0226",
                        "this task can fail and nothing handles it",
                        Some("handle the error in the function, or in a `spawn:` block"),
                    );
                }
            }
        }
        let func = self.add_inline(inner, argc, "spawn");
        // A view only describes: it cannot start anything.
        b.writes = true;
        b.emit(Instr::Spawn {
            func,
            args: first,
            argc,
        });
        Ok(())
    }

    /// Copies `self`, if there is one, and the variables around here to consecutive registers.
    /// Returns the first, how many, and the function that receives them.
    fn capture(b: &mut Body, pos: Pos) -> Res<(Reg, u32, Body)> {
        let mut captured: Vec<(String, Local)> = Vec::new();
        for (name, local) in b.scopes.iter().rev().flatten() {
            if !captured.iter().any(|(n, _)| n == name) {
                captured.push((name.clone(), local.clone()));
            }
        }
        captured.sort_by_key(|(_, local)| local.reg);
        let own = u32::from(b.self_type.is_some());
        let argc = count(captured.len()) + own;
        let first = Self::register(b, pos, argc)?;
        if own == 1 {
            b.emit(Instr::Move { dst: first, src: 0 });
        }
        for (dst, (_, local)) in (first + own..).zip(&captured) {
            let src = local.reg;
            b.emit(Instr::Move { dst, src });
        }

        let mut inner = Body::new(Ty::Unit);
        inner.line = pos.line;
        inner.component = b.component;
        inner.self_type = b.self_type;
        inner.inline = true;
        Self::register(&mut inner, pos, argc)?;
        for (reg, (name, local)) in (own..).zip(captured) {
            let local = Local {
                reg,
                mutable: false,
                ..local
            };
            inner.scopes[0].insert(name, local);
        }
        Ok((first, argc, inner))
    }

    /// Ends a function that has no name in the program. Returns its index.
    fn add_inline(&mut self, mut body: Body, params: u32, name: &str) -> u32 {
        body.emit(Instr::Return { src: None });
        let header = Header {
            params,
            public: false,
            method_of: body.self_type.map(count),
            drops: false,
            is_async: body.is_async,
        };
        let func = count(self.first_handler + self.handlers.len());
        self.handlers.push(body.finish(name, self.current, header));
        func
    }
}

/// What a `spawn` runs.
#[derive(Clone, Copy)]
pub(super) enum Task<'a> {
    Call(&'a Expr),
    Block(&'a Block),
}
