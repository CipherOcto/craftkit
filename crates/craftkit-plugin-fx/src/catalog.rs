//! The **catalogue** of effects.
//!
//! An effect is a **catalogue entry**: an id, a name, a category and a
//! set of **parameters** — and every parameter has a **kind**, a bound
//! and a **default**. The catalogue is the table the battery reads
//! from, and not only to read: a parameter that is written into an
//! effect is **checked** against the table, so that a parameter the
//! catalogue does not have is refused, and a value that is not of the
//! parameter's kind is refused.
//!
//! The catalogue is the **kit's own** and it is small on purpose: this
//! tree renders nothing, and a table of effects that nothing draws
//! would be a list of names. What the table holds is the **shape** of
//! an effect — and every row of it is a row the battery obeys.
//!
//! # What the port found
//!
//! - **The upstream's catalogue is hundreds of effects and v2's is a
//!   dozen.** The upstream renders its effects, and so every effect
//!   carries whether it runs on the GPU and whether it takes a float.
//!   This tree draws nothing, and so it keeps the shape and drops the
//!   flags.
//! - **The upstream's parameters carry two bounds**: the bounds of the
//!   value and the bounds of the slider that sets it. Here a parameter
//!   has **one** bound, and a value outside it is **refused** rather
//!   than clamped.
//! - **The upstream refuses a parameter it does not know** and names
//!   the ones it does. Here the same refusal is made, and it is made
//!   at the **write**: the catalogue is the gate, and not only the
//!   list.
//!
//! # What it does not do
//!
//! - **The upstream shows only the controls a popup selects** — the
//!   channel of a levels effect, say. Here every parameter of an
//!   effect is there, and every one of them is addressable.
//! - **The upstream's effects take colours and textures.** This tree's
//!   parameters are a number, a yes or a no, or one of a list, and
//!   there is no fourth kind.

use craftkit_derive::commands;

use craftkit_sdk::serde_json;
use craftkit_sdk::{EngineError, Outcome, Text};

use crate::Seg;

/// The **kind** of a parameter, and what it holds.
#[derive(Clone, Copy)]
pub enum ParamKind {
    /// A number between two bounds.
    Number {
        /// The smallest it may be.
        min: f64,
        /// The largest it may be.
        max: f64,
        /// What it is when it is new.
        default: f64,
    },
    /// A yes or a no.
    Boolean {
        /// What it is when it is new.
        default: bool,
    },
    /// One of a list of numbers.
    Popup {
        /// The options, each with the number it stands for.
        options: &'static [(&'static str, f64)],
        /// Which option it is when it is new.
        default: usize,
    },
}

impl ParamKind {
    /// The **name** of the kind, for the answer.
    pub fn name(&self) -> &'static str {
        match self {
            ParamKind::Number { .. } => "number",
            ParamKind::Boolean { .. } => "boolean",
            ParamKind::Popup { .. } => "popup",
        }
    }

    /// The **value** a parameter of this kind has when it is new.
    pub fn default_value(&self) -> serde_json::Value {
        match self {
            ParamKind::Number { default, .. } => serde_json::json!(*default),
            ParamKind::Boolean { default } => serde_json::json!(*default),
            ParamKind::Popup { options, default } => {
                let value = options.get(*default).map(|(_, value)| *value).unwrap_or(0.0);
                serde_json::json!(value)
            }
        }
    }

    /// Whether a **value** is one of this kind.
    ///
    /// A value that is not is **refused**, and the refusal says what
    /// the kind is and what the value was. A number outside its bounds
    /// is refused too: the tree refuses and it does not clamp.
    pub fn accepts(&self, value: &serde_json::Value) -> Result<(), String> {
        match self {
            ParamKind::Number { min, max, .. } => {
                let Some(number) = value.as_f64() else {
                    return Err("a number, and this is not one".to_string());
                };
                if !number.is_finite() {
                    return Err("a number, and this is not one".to_string());
                }
                if number < *min || number > *max {
                    return Err(format!("between {min} and {max}, and {number} is not in it"));
                }
                Ok(())
            }
            ParamKind::Boolean { .. } => {
                if value.is_boolean() {
                    Ok(())
                } else {
                    Err("a yes or a no, and this is not one".to_string())
                }
            }
            ParamKind::Popup { options, .. } => {
                let Some(number) = value.as_f64() else {
                    return Err("one of its options, and this is not one of them".to_string());
                };
                if options.iter().any(|(_, option)| *option == number) {
                    Ok(())
                } else {
                    let labels = options.iter().map(|(label, _)| *label).collect::<Vec<_>>().join(", ");
                    Err(format!("one of {labels}, and {number} is not one of them"))
                }
            }
        }
    }
}

/// A **parameter** of an effect.
pub struct ParamSpec {
    /// What it is called, in a path.
    pub id: &'static str,
    /// What it is called, for a person.
    pub name: &'static str,
    /// What kind of thing it is.
    pub kind: ParamKind,
}

/// An **effect**: what it is and what it takes.
pub struct EffectSpec {
    /// What it is called, in a path.
    pub id: &'static str,
    /// What it is called, for a person.
    pub name: &'static str,
    /// Where it sits in the tree's own order of kinds.
    pub category: &'static str,
    /// The parameters it takes.
    pub params: &'static [ParamSpec],
}

/// The **catalogue**: the effects there are.
///
/// This is the kit's own and it is deliberately small — a tree that
/// renders its effects has hundreds of them, and this tree renders
/// nothing. What the table holds is the shape of an effect, and every
/// row of it is a row the battery obeys: a parameter that is not in a
/// row is refused, and a value that is not of the parameter's kind is
/// refused.
const CATALOGUE: &[EffectSpec] = &[
    EffectSpec {
        id: "blur",
        name: "Blur",
        category: "blur",
        params: &[ParamSpec {
            id: "radius",
            name: "Radius",
            kind: ParamKind::Number { min: 0.0, max: 100.0, default: 0.0 },
        }],
    },
    EffectSpec {
        id: "chroma_key",
        name: "Chroma Key",
        category: "key",
        params: &[
            ParamSpec {
                id: "similarity",
                name: "Similarity",
                kind: ParamKind::Number { min: 0.0, max: 100.0, default: 10.0 },
            },
            ParamSpec {
                id: "smoothness",
                name: "Smoothness",
                kind: ParamKind::Number { min: 0.0, max: 100.0, default: 0.0 },
            },
            ParamSpec { id: "spill", name: "Spill", kind: ParamKind::Boolean { default: false } },
        ],
    },
    EffectSpec {
        id: "contrast",
        name: "Contrast",
        category: "color",
        params: &[ParamSpec {
            id: "amount",
            name: "Amount",
            kind: ParamKind::Number { min: -100.0, max: 100.0, default: 0.0 },
        }],
    },
    EffectSpec {
        id: "glow",
        name: "Glow",
        category: "stylize",
        params: &[
            ParamSpec {
                id: "radius",
                name: "Radius",
                kind: ParamKind::Number { min: 0.0, max: 100.0, default: 0.0 },
            },
            ParamSpec {
                id: "intensity",
                name: "Intensity",
                kind: ParamKind::Number { min: 0.0, max: 100.0, default: 0.0 },
            },
        ],
    },
    EffectSpec {
        id: "hue_sat",
        name: "Hue / Saturation",
        category: "color",
        params: &[
            ParamSpec {
                id: "hue",
                name: "Hue",
                kind: ParamKind::Number { min: -180.0, max: 180.0, default: 0.0 },
            },
            ParamSpec {
                id: "saturation",
                name: "Saturation",
                kind: ParamKind::Number { min: 0.0, max: 100.0, default: 0.0 },
            },
            ParamSpec {
                id: "lightness",
                name: "Lightness",
                kind: ParamKind::Number { min: -100.0, max: 100.0, default: 0.0 },
            },
        ],
    },
    EffectSpec {
        id: "levels",
        name: "Levels",
        category: "color",
        params: &[
            ParamSpec {
                id: "input_low",
                name: "Input Low",
                kind: ParamKind::Number { min: 0.0, max: 100.0, default: 0.0 },
            },
            ParamSpec {
                id: "input_high",
                name: "Input High",
                kind: ParamKind::Number { min: 0.0, max: 100.0, default: 100.0 },
            },
            ParamSpec {
                id: "output_low",
                name: "Output Low",
                kind: ParamKind::Number { min: 0.0, max: 100.0, default: 0.0 },
            },
            ParamSpec {
                id: "output_high",
                name: "Output High",
                kind: ParamKind::Number { min: 0.0, max: 100.0, default: 100.0 },
            },
        ],
    },
    EffectSpec {
        id: "noise",
        name: "Noise",
        category: "stylize",
        params: &[
            ParamSpec {
                id: "amount",
                name: "Amount",
                kind: ParamKind::Number { min: 0.0, max: 100.0, default: 0.0 },
            },
            ParamSpec { id: "monochrome", name: "Monochrome", kind: ParamKind::Boolean { default: false } },
        ],
    },
    EffectSpec {
        id: "pixelate",
        name: "Pixelate",
        category: "stylize",
        params: &[ParamSpec {
            id: "size",
            name: "Size",
            kind: ParamKind::Number { min: 1.0, max: 100.0, default: 10.0 },
        }],
    },
    EffectSpec {
        id: "posterize",
        name: "Posterize",
        category: "stylize",
        params: &[ParamSpec {
            id: "steps",
            name: "Steps",
            kind: ParamKind::Popup {
                options: &[("2", 2.0), ("4", 4.0), ("8", 8.0), ("16", 16.0)],
                default: 0,
            },
        }],
    },
    EffectSpec {
        id: "rotate",
        name: "Rotate",
        category: "transform",
        params: &[ParamSpec {
            id: "angle",
            name: "Angle",
            kind: ParamKind::Number { min: -360.0, max: 360.0, default: 0.0 },
        }],
    },
    EffectSpec {
        id: "sepia",
        name: "Sepia",
        category: "color",
        params: &[ParamSpec {
            id: "amount",
            name: "Amount",
            kind: ParamKind::Number { min: 0.0, max: 100.0, default: 0.0 },
        }],
    },
    EffectSpec {
        id: "wave",
        name: "Wave",
        category: "distort",
        params: &[
            ParamSpec {
                id: "shape",
                name: "Shape",
                kind: ParamKind::Popup {
                    options: &[("sine", 0.0), ("square", 1.0), ("triangle", 2.0)],
                    default: 0,
                },
            },
            ParamSpec {
                id: "wavelength",
                name: "Wavelength",
                kind: ParamKind::Number { min: 1.0, max: 500.0, default: 100.0 },
            },
            ParamSpec {
                id: "amplitude",
                name: "Amplitude",
                kind: ParamKind::Number { min: 0.0, max: 100.0, default: 0.0 },
            },
        ],
    },
];

/// The **effect** an id says, if there is one.
///
/// The name is the kit's own, and the case does not matter.
pub fn spec_of(id: &str) -> Option<&'static EffectSpec> {
    let wanted = id.trim();
    CATALOGUE.iter().find(|spec| spec.id.eq_ignore_ascii_case(wanted))
}

/// The **names** of the effects there are.
pub fn names() -> String {
    CATALOGUE.iter().map(|spec| spec.id).collect::<Vec<_>>().join(", ")
}

/// The **parameters** of an effect, by name.
pub fn param_names(spec: &EffectSpec) -> String {
    spec.params.iter().map(|param| param.id).collect::<Vec<_>>().join(", ")
}

/// The **entry** of an effect, as it is read out.
pub fn entry_of(spec: &EffectSpec) -> serde_json::Value {
    serde_json::json!({
        "id": spec.id,
        "name": spec.name,
        "category": spec.category,
        "params": spec.params.iter().map(parameter_of).collect::<Vec<_>>(),
    })
}

/// The **parameter** of an effect, as it is read out.
pub fn parameter_of(param: &ParamSpec) -> serde_json::Value {
    let mut value = serde_json::json!({
        "id": param.id,
        "name": param.name,
        "kind": param.kind.name(),
        "default": param.kind.default_value(),
    });
    match param.kind {
        ParamKind::Number { min, max, .. } => {
            value["min"] = serde_json::json!(min);
            value["max"] = serde_json::json!(max);
        }
        ParamKind::Boolean { .. } => {}
        ParamKind::Popup { options, .. } => {
            value["options"] = serde_json::json!(
                options
                    .iter()
                    .map(|(label, number)| serde_json::json!({
                        "label": label,
                        "value": number,
                    }))
                    .collect::<Vec<_>>()
            );
        }
    }
    value
}

/// The **value** a property holds.
///
/// A property that has keyframes holds its value inside itself, and a
/// plain property is its value. A property whose value is **not there**
/// holds nothing at all, and nothing is not checked: an absent value
/// is not a zero.
pub(crate) fn held_value(value: &serde_json::Value) -> Option<&serde_json::Value> {
    let Some(object) = value.as_object() else { return Some(value) };
    if !object.contains_key("keys") {
        return Some(value);
    }
    object.get("value")
}

/// Check a **write** into a parameter of an effect.
///
/// The path names an effect by its number and a parameter by its name,
/// and the catalogue says what the parameter is. A parameter the
/// catalogue does not have is refused, and so is a value that is not
/// of the parameter's kind: the catalogue is the gate, and not only
/// the list.
///
/// A path that is not about an effect is **not** checked here: this is
/// the catalogue's gate and not the paths'.
pub fn check_parameter(
    props: &serde_json::Value,
    segments: &[Seg],
    path: &str,
    value: &serde_json::Value,
) -> Result<(), String> {
    let Some((first, rest)) = segments.split_first() else { return Ok(()) };
    if !matches!(first, Seg::Match(name, 1) if name == "effects") {
        return Ok(());
    }
    let Some(Seg::Index(index)) = rest.first() else { return Ok(()) };
    let Some(instance) = props
        .get("effects")
        .and_then(|effects| effects.as_array())
        .and_then(|effects| effects.get(index.checked_sub(1)?))
    else {
        return Ok(());
    };
    let Some(id) = instance.get("effect").and_then(|effect| effect.as_str()) else { return Ok(()) };
    let Some(spec) = spec_of(id) else {
        return Err(format!("the effect number {index} is not one this tree has"));
    };
    let Some(Seg::Match(name, occurrence)) = rest.get(1) else { return Ok(()) };
    if *occurrence != 1 {
        return Err(format!("a parameter of an effect is named by itself, and `{path}` is not"));
    }
    if rest.len() > 2 {
        return Err(format!("a parameter of an effect holds a value, and `{path}` is a group"));
    }
    let Some(param) = spec.params.iter().find(|param| param.id.eq_ignore_ascii_case(name)) else {
        return Err(format!(
            "the effect `{}` has no parameter `{name}`: it takes {}",
            spec.id,
            param_names(spec)
        ));
    };
    // A property whose value is not there holds nothing, and nothing is
    // not checked: an absent value is not a zero.
    if let Some(held) = held_value(value) {
        param.kind.accepts(held).map_err(|why| format!("`{name}` of the effect `{}` is {why}", spec.id))?;
    }
    Ok(())
}

commands! {
    /// The **catalogue** of effects: what an effect is, and what it takes.
    ///
    /// The whole table is read out, or one entry of it, or one
    /// **parameter** of one entry. An effect that is not in the table
    /// is refused, and so is a parameter the effect does not take.
    ///
    /// The table is the **gate** as well: a parameter that is written
    /// into an effect is checked against the row it belongs to, and a
    /// value that is not of the parameter's kind is refused.
    fx.effect.catalog {
        area: "fx",
        layer: "fx",
        icon: "list",
        params: {
            /// Which effect, if one. Without it the whole table is read.
            effect: Option<Text>,
            /// Which parameter of that effect. It needs the effect too.
            parameter: Option<Text>,
            /// A filter: the entries whose id, name or category hold it.
            filter: Option<Text>,
        },
        run: {
            let id = "fx.effect.catalog".to_string();
            let wanted = self.effect.clone().map(|text| text.0.trim().to_string());
            let parameter = self.parameter.clone().map(|text| text.0.trim().to_string());
            let filter = self.filter.clone().map(|text| text.0.trim().to_lowercase());
            if parameter.is_some() && wanted.is_none() {
                return Err(EngineError::Failed {
                    id,
                    message: "a parameter is a parameter of an effect: name the effect too".to_string(),
                });
            }
            let mut entries: Vec<&'static EffectSpec> = CATALOGUE.iter().collect();
            if let Some(filter) = &filter {
                entries.retain(|spec| {
                    spec.id.to_lowercase().contains(filter)
                        || spec.name.to_lowercase().contains(filter)
                        || spec.category.to_lowercase().contains(filter)
                });
            }
            let one = match &wanted {
                None => None,
                Some(wanted) => {
                    let Some(spec) = spec_of(wanted) else {
                        return Err(EngineError::Failed {
                            id,
                            message: format!(
                                "there is no effect `{wanted}`: the effects are {}",
                                names()
                            ),
                        });
                    };
                    if !entries.iter().any(|entry| entry.id == spec.id) {
                        return Err(EngineError::Failed {
                            id,
                            message: format!(
                                "the effect `{}` does not hold the filter `{}`",
                                spec.id,
                                filter.clone().unwrap_or_default()
                            ),
                        });
                    }
                    Some(spec)
                }
            };
            let one_parameter = match (&one, &parameter) {
                (None, None) => None,
                (None, Some(_)) => None,
                (Some(_spec), None) => None,
                (Some(spec), Some(name)) => {
                    let Some(param) = spec.params.iter().find(|param| param.id.eq_ignore_ascii_case(name))
                    else {
                        return Err(EngineError::Failed {
                            id,
                            message: format!(
                                "the effect `{}` has no parameter `{name}`: it takes {}",
                                spec.id,
                                param_names(spec)
                            ),
                        });
                    };
                    Some(param)
                }
            };
            let effects: Vec<serde_json::Value> =
                entries.iter().map(|spec| entry_of(spec)).collect();
            let mut data = serde_json::json!({ "effects": effects, "count": entries.len() });
            if let Some(spec) = one {
                data["effect"] = entry_of(spec);
            }
            if let Some(param) = one_parameter {
                data["parameter"] = parameter_of(param);
            }
            let message = match (one, one_parameter) {
                (Some(spec), Some(param)) => {
                    format!("the parameter `{}` of the effect `{}`", param.id, spec.id)
                }
                (Some(spec), None) => format!("the effect `{}`", spec.id),
                _ => format!("there are {} effects", entries.len()),
            };
            Ok(Outcome::new(message).with_data(data))

        }
    }
}
