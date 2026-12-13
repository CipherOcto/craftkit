//! The **render queue**: the renders that are asked for.
//!
//! A render is a **job**: a composition, a set of **settings**, and an
//! **output** — the picture it would write, and where.
//!
//! The job is a **node** of the kind `film.render`, and it lives under
//! the composition it renders. The **queue** is not written down
//! anywhere: it is every `film.render` node of the document, in the
//! order the tree holds them, and it is read back in that order.
//!
//! # What is stored and what is derived
//!
//! The **facts** of a job are the facts of the composition it renders
//! (its size), the **settings** it is rendered with, and the **output**
//! it writes. Everything else is **derived** and is derived where it is
//! read:
//!
//! - the **frames** it covers — the first frame and how many — follow
//!   from the span and from the composition;
//! - the **size** of its pictures follows from the composition's size,
//!   the resolution, the crop and the resize;
//! - the **files** it would write follow from the template and from the
//!   frames it covers.
//!
//! Nothing derived is written down, so nothing derived can be wrong.
//!
//! # The output
//!
//! The tree writes **pictures** and not movies: its rasteriser writes a
//! **PNG** and nothing else, so `png` is the one format and every other
//! format is **refused by name**. The upstream's fourteen formats —
//! H.264, HEVC, AV1, ProRes, uncompressed, WebM, PNG, JPEG, TIFF,
//! OpenEXR, Targa, GIF, WAV and AIFF — are the formats of movies and of
//! pictures, and the tree has the encoder of one of them.
//!
//! And so the output module of the tree is the output module of a
//! **picture**: its format, its channels, its alpha, its template, its
//! crop and its resize. The fields of a movie — the bitrate, the
//! keyframe interval, the codec, the ProRes profile, the OpenEXR
//! compression, the Opus bitrate — are **not there**, because the tree
//! writes no movie.
//!
//! # The template
//!
//! The template is the path of the files, and it may say three things:
//!
//! - `[compName]` — the name of the composition;
//! - `[frameNumber]` — the number of the frame, in four digits;
//! - `[fileExtension]` — `png`.
//!
//! A template must say `[frameNumber]`: the tree writes one file for
//! every frame, and a render never writes one file twice. A template
//! that does not name the frame is **refused**, and so is a template
//! that says anything else.
//!
//! # What the port found
//!
//! - **The upstream's queue is a thing of the project** — a list beside
//!   the compositions, with its own templates and its own preferences.
//!   Here the queue is **the tree**: a job is a node, under the
//!   composition it renders, and the order of the queue is the order of
//!   the nodes.
//! - **The upstream's composition carries a width and a height.** The
//!   tree's does not, so the size of a render is **given** when it is
//!   queued, and everything that follows from it is derived.
//! - **The upstream clamps** the resolution, the crop, the resize, the
//!   quality, the bitrate and the sample rate. The tree **refuses** the
//!   bounds it has, and has no field for the ones it has not.
//! - **The upstream's span is exclusive at its end**; the tree's span
//!   is **inclusive**, like the tree's own work area.
//! - **The upstream renders.** The tree does not: a job says what it
//!   would write, and no file is written.
//!
//! # What it does not do
//!
//! - **Nothing is rendered**: the tree draws no frame and writes no
//!   file.
//! - **There is no movie**: no bitrate, no codec, no keyframe interval.
//! - **There is no template library and no preference**: the upstream
//!   keeps a library of templates beside the queue, and the tree has
//!   none.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Bool, EngineError, NodeRef, Number, Outcome, Session, Text};

use crate::rates::rate_of;
use crate::workarea::work_area_of;

/// The **formats** the tree writes: the ones its own rasteriser has.
const FORMATS: [&str; 1] = ["png"];

/// The **formats** the tree does not write, and refuses by name.
const REFUSED_FORMATS: [&str; 13] = [
    "h264",
    "hevc",
    "av1",
    "prores",
    "uncompressed",
    "webm",
    "jpeg",
    "tiff",
    "exr",
    "targa",
    "gif",
    "wav",
    "aiff",
];

/// The **qualities** a render may be made at.
const QUALITIES: [&str; 2] = ["best", "draft"];

/// The **spans** a render may cover.
const SPANS: [&str; 3] = ["work_area", "length", "custom"];

/// The **guide layers** of a render.
const GUIDE_LAYERS: [&str; 2] = ["current", "all_off"];

/// The **colour depths** of a render.
const COLOR_DEPTHS: [&str; 4] = ["current", "8", "16", "32"];

/// The **proxies** a render may use.
const PROXY_USES: [&str; 4] = ["current", "all", "comp_only", "none"];

/// The **channels** a picture may have.
const CHANNELS: [&str; 2] = ["rgb", "rgba"];

/// The **alphas** a picture may have.
const ALPHAS: [&str; 2] = ["straight", "premultiplied"];

/// The **least** a side of a picture may be, in pixels.
const MIN_RENDER_SIDE: u64 = 1;

/// The **most** a side of a picture may be, in pixels.
const MAX_RENDER_SIDE: u64 = 30_000;

/// The **least** the **resolution** of a render may be.
const MIN_RESOLUTION: f64 = 0.01;

/// The **most** the **resolution** of a render may be.
const MAX_RESOLUTION: f64 = 4.0;

/// The **most** a **crop edge** may be, in pixels.
const MAX_CROP_EDGE: i64 = 20_000;

/// The **most** the **frames per second** of a rate may be.
const MAX_RATE_FPS: f64 = 1_000.0;

/// The **template** a render writes by default.
const DEFAULT_TEMPLATE: &str = "[compName].[frameNumber].[fileExtension]";

/// The **item** a node is, if it is one.
fn the_item<'a>(
    session: &'a Session,
    command: &str,
    node: u64,
) -> Result<&'a craftkit_sdk::Node, EngineError> {
    let Some(found) = session.document().node(node) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no item `{node}`"),
        });
    };
    if found.kind != "film.item" {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the node `{node}` is a `{}` and not an item", found.kind),
        });
    }
    Ok(found)
}

/// The **render** a node is, if it is one.
fn the_render<'a>(
    session: &'a Session,
    command: &str,
    node: u64,
) -> Result<&'a craftkit_sdk::Node, EngineError> {
    let Some(found) = session.document().node(node) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no render `{node}`"),
        });
    };
    if found.kind != "film.render" {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the node `{node}` is a `{}` and not a render", found.kind),
        });
    }
    Ok(found)
}

/// A **whole number**, and not less than nothing.
fn whole(command: &str, value: f64, what: &str) -> Result<i64, EngineError> {
    if !value.is_finite() || value.fract() != 0.0 {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("{what} is a whole number"),
        });
    }
    Ok(value as i64)
}

/// A **side** of a picture: a whole number of pixels, inside the bound.
fn side(command: &str, value: f64, what: &str) -> Result<u64, EngineError> {
    let side = whole(command, value, what)?;
    if side < MIN_RENDER_SIDE as i64 || side > MAX_RENDER_SIDE as i64 {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!(
                "{what} is between {MIN_RENDER_SIDE} and {MAX_RENDER_SIDE} pixels, and it is not"
            ),
        });
    }
    Ok(side as u64)
}

/// The **settings** a render has, as they are written down.
fn default_settings() -> Json {
    json!({
        "quality": "best",
        "resolution": 1.0,
        "span": { "kind": "work_area" },
        "frame_rate": Json::Null,
        "motion_blur": true,
        "guide_layers": "all_off",
        "color_depth": "current",
        "proxy_use": "current",
    })
}

/// The **output** a render has, as it is written down.
fn default_output() -> Json {
    json!({
        "format": "png",
        "channels": "rgb",
        "alpha": "straight",
        "template": DEFAULT_TEMPLATE,
        "crop": { "top": 0, "left": 0, "bottom": 0, "right": 0 },
        "resize": { "enabled": false, "width": Json::Null, "height": Json::Null },
    })
}

/// The **composition** a render is of.
fn comp_of<'a>(session: &'a Session, job: &craftkit_sdk::Node) -> Option<&'a craftkit_sdk::Node> {
    let item = job.data.get("item").and_then(|item| item.as_u64())?;
    session.document().node(item)
}

/// The **length** of a composition in frames: the end of the longest of
/// its tracks.
fn length_of(comp: &craftkit_sdk::Node) -> u64 {
    comp.children
        .iter()
        .filter(|child| child.kind == "film.track")
        .map(|track| {
            track
                .children
                .iter()
                .filter(|child| child.kind == "film.clip")
                .filter_map(|child| {
                    let start = child.data.get("start").and_then(|start| start.as_u64())?;
                    let duration = child.data.get("duration").and_then(|duration| duration.as_u64())?;
                    Some(start + duration)
                })
                .max()
                .unwrap_or(0)
        })
        .max()
        .unwrap_or(0)
}

/// The **frames** a render covers: its first frame and how many.
///
/// The span of a render is **derived**: the work area of the
/// composition, or the whole of it, or the two frames the caller named.
fn frames_of(settings: &Json, comp: &craftkit_sdk::Node) -> (u64, u64) {
    let length = length_of(comp);
    let span = settings.get("span").cloned().unwrap_or(Json::Null);
    let kind = span.get("kind").and_then(|kind| kind.as_str()).unwrap_or("work_area");
    match kind {
        "length" => (0, length),
        "custom" => {
            let start = span.get("start").and_then(|start| start.as_u64()).unwrap_or(0);
            let end = span.get("end").and_then(|end| end.as_u64()).unwrap_or(start);
            (start, end.saturating_sub(start).saturating_add(1))
        }
        _ => match work_area_of(comp) {
            Some((start, end)) => (start, end.saturating_sub(start).saturating_add(1)),
            None => (0, length),
        },
    }
}

/// The **size** of the pictures a render writes.
///
/// The size of the composition, multiplied by the resolution, less the
/// crop, and then the resize if there is one. A crop that eats the
/// whole picture is **refused** — and the tree refuses it where the
/// upstream clamps it to one pixel.
fn size_of(job: &craftkit_sdk::Node, settings: &Json, output: &Json) -> Result<(u64, u64), String> {
    let base = job.data.get("size").cloned().unwrap_or(Json::Null);
    let width = base.get("width").and_then(|width| width.as_u64()).unwrap_or(0);
    let height = base.get("height").and_then(|height| height.as_u64()).unwrap_or(0);
    let resolution = settings.get("resolution").and_then(|resolution| resolution.as_f64()).unwrap_or(1.0);
    let mut scaled_width = (width as f64 * resolution).round().max(1.0) as i64;
    let mut scaled_height = (height as f64 * resolution).round().max(1.0) as i64;
    let crop = output.get("crop").cloned().unwrap_or(Json::Null);
    let cut = |edge: &str| crop.get(edge).and_then(|cut| cut.as_i64()).unwrap_or(0);
    scaled_width -= cut("left") + cut("right");
    scaled_height -= cut("top") + cut("bottom");
    let resize = output.get("resize").cloned().unwrap_or(Json::Null);
    if resize.get("enabled").and_then(|enabled| enabled.as_bool()).unwrap_or(false) {
        let resized_width = resize.get("width").and_then(|width| width.as_u64());
        let resized_height = resize.get("height").and_then(|height| height.as_u64());
        if let Some(resized_width) = resized_width {
            scaled_width = resized_width as i64;
        }
        if let Some(resized_height) = resized_height {
            scaled_height = resized_height as i64;
        }
    }
    if scaled_width < 1 || scaled_height < 1 {
        return Err("the crop eats the whole picture".to_string());
    }
    Ok((scaled_width as u64, scaled_height as u64))
}

/// The **path** a template says for one frame.
fn expand(template: &str, comp_name: &str, frame: u64) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = template;
    while let Some(open) = rest.find('[') {
        out.push_str(&rest[..open]);
        let Some(close) = rest[open..].find(']') else {
            return Err(format!("the template `{template}` has a `[` and no `]`"));
        };
        let name = &rest[open + 1..open + close];
        match name {
            "compName" => out.push_str(comp_name),
            "frameNumber" => out.push_str(&format!("{frame:04}")),
            "fileExtension" => out.push_str("png"),
            other => return Err(format!("`[{other}]` is not a thing a path may say")),
        }
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// The **first file** a render would write, if it can be worked out.
fn first_file(session: &Session, job: &craftkit_sdk::Node) -> Option<String> {
    let settings = job.data.get("settings")?.clone();
    let output = job.data.get("output")?.clone();
    let comp = comp_of(session, job)?;
    let template = output.get("template")?.as_str()?;
    let (first, _) = frames_of(&settings, comp);
    expand(template, &comp.name, first).ok()
}

/// The **first files** every other render writes: the files that are
/// already taken.
fn files_taken(session: &Session, except: u64) -> Vec<String> {
    session
        .document()
        .walk()
        .filter(|node| node.kind == "film.render" && node.id != except)
        .filter_map(|node| first_file(session, node))
        .collect()
}

/// The **facts of a render**, derived: the frames it covers, the size
/// of its pictures and the first file it would write.
fn facts_of(session: &Session, job: &craftkit_sdk::Node) -> Json {
    let settings = job.data.get("settings").cloned().unwrap_or(Json::Null);
    let output = job.data.get("output").cloned().unwrap_or(Json::Null);
    let comp = comp_of(session, job);
    let (first, count) = match comp {
        Some(comp) => frames_of(&settings, comp),
        None => (0, 0),
    };
    let size = size_of(job, &settings, &output).ok();
    let file = first_file(session, job);
    json!({
        "id": job.id,
        "name": job.name,
        "item": job.data.get("item").cloned().unwrap_or(Json::Null),
        "status": "queued",
        "settings": settings,
        "output": output,
        "first_frame": first,
        "frames": count,
        "size": match size {
            Some((width, height)) => json!({ "width": width, "height": height }),
            None => Json::Null,
        },
        "first_file": match file {
            Some(file) => Json::String(file),
            None => Json::Null,
        },
    })
}

/// The **name** of a thing in a list of names, if it is one of them.
fn one_of(command: &str, value: &str, names: &[&str], what: &str) -> Result<String, EngineError> {
    let trimmed = value.trim();
    if names.contains(&trimmed) {
        return Ok(trimmed.to_string());
    }
    Err(EngineError::Failed {
        id: command.to_string(),
        message: format!("`{trimmed}` is not {what}: the {what}s are {}", names.join(", ")),
    })
}

commands! {
    /// **Queue** a render of a composition.
    ///
    /// The render is a **node** of the kind `film.render`, and it lives
    /// under the composition it renders. The queue is the tree: every
    /// render of the document, in the order the document holds them.
    ///
    /// The **size** is the size of the composition, in pixels, and it is
    /// **given**: the tree's compositions have no size of their own.
    /// A side outside the bound is **refused**.
    film.render.queue {
        area: "film",
        layer: "film",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The composition that is rendered.
            item: NodeRef,
            /// How wide the composition is, in pixels.
            width: Number,
            /// How tall the composition is, in pixels.
            height: Number,
            /// What to call the render.
            name: Option<Text>,
        },
        run: {
            let id = "film.render.queue".to_string();
            let item = self.item.0;
            let comp = the_item(session, &id, item)?;
            // The **size** of the composition: given, and inside the bound.
            let width = side(&id, self.width.0, "a side of the composition")?;
            let height = side(&id, self.height.0, "a side of the composition")?;
            let name = match &self.name {
                Some(name) => {
                    let name = name.0.trim().to_string();
                    if name.is_empty() {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: "a render has a name".to_string(),
                        });
                    }
                    name
                }
                None => comp.name.clone(),
            };
            let data = json!({
                "item": item,
                "size": { "width": width, "height": height },
                "settings": default_settings(),
                "output": default_output(),
            });
            let render = session.document_mut()?.add_node_with_under(Some(item), name.clone(), "film.render", None, data);
            // The **first file** of the render: it may not be a file
            // another render writes.
            if let Some(node) = session.document().node(render)
                && let Some(file) = first_file(session, node)
            {
                let taken = files_taken(session, render);
                if taken.contains(&file) {
                    let _ = session.document_mut()?.take_node(render);
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("a render never writes one file twice, and `{file}` is written already"),
                    });
                }
            }
            let node = session.document().node(render);
            let facts = node.map(|node| facts_of(session, node)).unwrap_or(Json::Null);
            Ok(Outcome::changed(format!("the render `{name}` is queued")).with_data(json!({
                "render": render,
                "item": item,
                "render_facts": facts,
            })))

        }
    }

    /// Set the **settings** of a queued render.
    ///
    /// The **quality** is `best` or `draft`. The **resolution** is the
    /// size of the pictures, as a fraction of the composition's, and
    /// outside its bound it is **refused** — where the upstream clamps
    /// it.
    ///
    /// The **span** is `work_area`, `length` or `custom`; a custom span
    /// says its **start** and its **end**, and a span that ends before
    /// it begins is **refused**. The span of the tree is **inclusive**,
    /// like the tree's own work area.
    ///
    /// The **frame rate** is the tree's own, and the **motion blur**, the
    /// **guide layers**, the **colour depth** and the **proxy use** are
    /// the settings of the upstream.
    film.render.settings {
        area: "film",
        layer: "film",
        icon: "sliders",
        mutates,
        undoable,
        params: {
            /// The render the settings are set on.
            render: NodeRef,
            /// The quality: `best` or `draft`.
            quality: Option<Text>,
            /// The resolution: the size of the pictures, as a fraction of
            /// the composition's.
            resolution: Option<Number>,
            /// The span: `work_area`, `length` or `custom`.
            span: Option<Text>,
            /// The first frame of a custom span.
            start: Option<Number>,
            /// The last frame of a custom span.
            end: Option<Number>,
            /// The frames per second: `25`, `23.976` or `30000/1001`.
            frame_rate: Option<Text>,
            /// Whether the motion blur is on.
            motion_blur: Option<Bool>,
            /// The guide layers: `current` or `all_off`.
            guide_layers: Option<Text>,
            /// The colour depth: `current`, `8`, `16` or `32`.
            color_depth: Option<Text>,
            /// The proxies: `current`, `all`, `comp_only` or `none`.
            proxy_use: Option<Text>,
        },
        run: {
            let id = "film.render.settings".to_string();
            let render = self.render.0;
            the_render(session, &id, render)?;
            let mut settings = session
                .document()
                .node(render)
                .and_then(|node| node.data.get("settings").cloned())
                .unwrap_or_else(default_settings);
            if let Some(quality) = &self.quality {
                settings["quality"] = Json::String(one_of(&id, &quality.0, &QUALITIES, "a quality")?);
            }
            if let Some(resolution) = &self.resolution {
                let resolution = resolution.0;
                if !resolution.is_finite() || resolution < MIN_RESOLUTION || resolution > MAX_RESOLUTION {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!(
                            "the resolution is between {MIN_RESOLUTION} and {MAX_RESOLUTION}, and it is not"
                        ),
                    });
                }
                settings["resolution"] = json!(resolution);
            }
            // The **span**: the two frames of a custom span, and the
            // span that says what they are.
            let named = match &self.span {
                Some(span) => Some(one_of(&id, &span.0, &SPANS, "a span")?),
                None => None,
            };
            let start = match &self.start {
                Some(start) => Some(whole(&id, start.0, "the first frame of the span")?),
                None => None,
            };
            let end = match &self.end {
                Some(end) => Some(whole(&id, end.0, "the last frame of the span")?),
                None => None,
            };
            let span = match (&named, start, end) {
                (Some(span), None, None) => json!({ "kind": span.clone() }),
                (Some(span), Some(start), Some(end)) if span == "custom" => {
                    if end < start {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("the span ends at frame {end}, and it begins at frame {start}"),
                        });
                    }
                    json!({ "kind": "custom", "start": start, "end": end })
                }
                (Some(span), Some(_), Some(_)) => {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("the span is `{span}`, and it takes no first frame and no last frame"),
                    });
                }
                (Some(_), Some(_), None) | (Some(_), None, Some(_)) => {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: "a custom span says its first frame and its last frame".to_string(),
                    });
                }
                (None, Some(start), Some(end)) => {
                    if end < start {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("the span ends at frame {end}, and it begins at frame {start}"),
                        });
                    }
                    json!({ "kind": "custom", "start": start, "end": end })
                }
                (None, Some(_), None) | (None, None, Some(_)) => {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: "a first frame and a last frame are a span of their own".to_string(),
                    });
                }
                (None, None, None) => settings.get("span").cloned().unwrap_or(json!({ "kind": "work_area" })),
            };
            settings["span"] = span;
            if let Some(rate) = &self.frame_rate {
                let (num, den) = rate_of(rate.0.trim()).map_err(|message| EngineError::Failed {
                    id: id.clone(),
                    message,
                })?;
                let fps = num as f64 / den as f64;
                if fps <= 0.0 || fps > MAX_RATE_FPS {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!(
                            "the frames per second of a render are between 0 and {MAX_RATE_FPS}, and `{fps}` is not"
                        ),
                    });
                }
                settings["frame_rate"] = json!({ "num": num, "den": den });
            }
            if let Some(motion_blur) = &self.motion_blur {
                settings["motion_blur"] = json!(motion_blur.0);
            }
            if let Some(guide_layers) = &self.guide_layers {
                settings["guide_layers"] =
                    Json::String(one_of(&id, &guide_layers.0, &GUIDE_LAYERS, "a guide layer setting")?);
            }
            if let Some(color_depth) = &self.color_depth {
                settings["color_depth"] =
                    Json::String(one_of(&id, &color_depth.0, &COLOR_DEPTHS, "a colour depth")?);
            }
            if let Some(proxy_use) = &self.proxy_use {
                settings["proxy_use"] = Json::String(one_of(&id, &proxy_use.0, &PROXY_USES, "a proxy use")?);
            }
            let Some(node) = session.document_mut()?.node_mut(render) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no render `{render}`"),
                });
            };
            node.data["settings"] = settings;
            let facts = session.document().node(render).map(|node| facts_of(session, node)).unwrap_or(Json::Null);
            Ok(Outcome::changed(format!("the settings of the render `{render}` are set")).with_data(json!({
                "render": render,
                "render_facts": facts,
            })))

        }
    }

    /// Set the **output** of a queued render: the picture it writes and
    /// where.
    ///
    /// The **format** is `png`: the tree writes pictures and not movies,
    /// and every other format is **refused by name**.
    ///
    /// The **template** is the path of the files, and it must say
    /// `[frameNumber]`: a render never writes one file twice. The
    /// **crop** and the **resize** are the upstream's, and outside their
    /// bounds they are **refused** — where the upstream clamps them.
    film.render.output {
        area: "film",
        layer: "film",
        icon: "sliders",
        mutates,
        undoable,
        params: {
            /// The render the output is set on.
            render: NodeRef,
            /// The format: `png`.
            format: Option<Text>,
            /// The channels: `rgb` or `rgba`.
            channels: Option<Text>,
            /// The alpha: `straight` or `premultiplied`.
            alpha: Option<Text>,
            /// The path of the files.
            template: Option<Text>,
            /// How many pixels the crop takes off the top.
            crop_top: Option<Number>,
            /// How many pixels the crop takes off the left.
            crop_left: Option<Number>,
            /// How many pixels the crop takes off the bottom.
            crop_bottom: Option<Number>,
            /// How many pixels the crop takes off the right.
            crop_right: Option<Number>,
            /// Whether the pictures are resized.
            resize: Option<Bool>,
            /// How wide the pictures are, when they are resized.
            resize_width: Option<Number>,
            /// How tall the pictures are, when they are resized.
            resize_height: Option<Number>,
        },
        run: {
            let id = "film.render.output".to_string();
            let render = self.render.0;
            the_render(session, &id, render)?;
            let mut output = session
                .document()
                .node(render)
                .and_then(|node| node.data.get("output").cloned())
                .unwrap_or_else(default_output);
            // The **format**: the one the tree's rasteriser writes.
            if let Some(format) = &self.format {
                let wanted = format.0.trim();
                if !FORMATS.contains(&wanted) {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!(
                            "the tree writes `{}` and no other format, and `{wanted}` is not one of them",
                            FORMATS[0]
                        ),
                    });
                }
                output["format"] = Json::String(wanted.to_string());
            }
            if let Some(channels) = &self.channels {
                output["channels"] = Json::String(one_of(&id, &channels.0, &CHANNELS, "a set of channels")?);
            }
            if let Some(alpha) = &self.alpha {
                let alpha = one_of(&id, &alpha.0, &ALPHAS, "an alpha")?;
                let channels = output.get("channels").and_then(|channels| channels.as_str()).unwrap_or("rgb");
                if channels == "rgb" {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("the picture has no alpha, and `{alpha}` is an alpha"),
                    });
                }
                output["alpha"] = Json::String(alpha);
            }
            // The **template**: the path of the files.
            if let Some(template) = &self.template {
                let template = template.0.trim().to_string();
                if template.is_empty() {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: "a template has a path in it".to_string(),
                    });
                }
                if !template.contains("[frameNumber]") {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!(
                            "a render never writes one file twice, and `{template}` does not name the frame"
                        ),
                    });
                }
                // The template says three things, and a fourth is refused.
                let mut rest = template.as_str();
                while let Some(open) = rest.find('[') {
                    let Some(close) = rest[open..].find(']') else {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("the template `{template}` has a `[` and no `]`"),
                        });
                    };
                    let name = &rest[open + 1..open + close];
                    if !["compName", "frameNumber", "fileExtension"].contains(&name) {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("`[{name}]` is not a thing a path may say"),
                        });
                    }
                    rest = &rest[open + close + 1..];
                }
                output["template"] = Json::String(template);
            }
            // The **crop**: four edges, and each of them inside its bound.
            let mut crop = output.get("crop").cloned().unwrap_or(json!({}));
            for (edge, value) in [
                ("top", &self.crop_top),
                ("left", &self.crop_left),
                ("bottom", &self.crop_bottom),
                ("right", &self.crop_right),
            ] {
                let Some(value) = value else { continue };
                let cut = whole(&id, value.0, "a crop edge")?;
                if cut.abs() > MAX_CROP_EDGE {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("a crop edge is between -{MAX_CROP_EDGE} and {MAX_CROP_EDGE} pixels, and it is not"),
                    });
                }
                crop[edge] = json!(cut);
            }
            output["crop"] = crop;
            // The **resize**: the size of the pictures, when there is one.
            let resize_width = match &self.resize_width {
                Some(width) => Some(side(&id, width.0, "a side of the picture")?),
                None => None,
            };
            let resize_height = match &self.resize_height {
                Some(height) => Some(side(&id, height.0, "a side of the picture")?),
                None => None,
            };
            let enabled = match &self.resize {
                Some(resize) => resize.0,
                None => output.get("resize").and_then(|resize| resize.get("enabled")).and_then(|enabled| enabled.as_bool()).unwrap_or(false),
            };
            if enabled && (resize_width.is_none() || resize_height.is_none()) {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a resize says how wide the picture is and how tall it is".to_string(),
                });
            }
            if !enabled && (resize_width.is_some() || resize_height.is_some()) {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a width and a height without a resize are not a resize".to_string(),
                });
            }
            output["resize"] = json!({
                "enabled": enabled,
                "width": resize_width,
                "height": resize_height,
            });
            // The **size** of the pictures: a crop that eats the whole
            // picture is refused.
            let settings = session
                .document()
                .node(render)
                .and_then(|node| node.data.get("settings").cloned())
                .unwrap_or_else(default_settings);
            let Some(node) = session.document().node(render) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no render `{render}`"),
                });
            };
            size_of(node, &settings, &output).map_err(|message| EngineError::Failed {
                id: id.clone(),
                message,
            })?;
            // The **first file** of the render: it may not be a file
            // another render writes.
            if let Some(node) = session.document_mut()?.node_mut(render) {
                node.data["output"] = output.clone();
            }
            let file = session.document().node(render).and_then(|node| {
                let comp = comp_of(session, node)?;
                let template = output.get("template")?.as_str()?;
                let (first, _) = frames_of(&settings, comp);
                expand(template, &comp.name, first).ok()
            });
            if let Some(file) = file {
                let taken = files_taken(session, render);
                if taken.contains(&file) {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("a render never writes one file twice, and `{file}` is written already"),
                    });
                }
            }
            let facts = session.document().node(render).map(|node| facts_of(session, node)).unwrap_or(Json::Null);
            Ok(Outcome::changed(format!("the output of the render `{render}` is set")).with_data(json!({
                "render": render,
                "render_facts": facts,
            })))

        }
    }

    /// Read the **render queue**, and a render of it.
    ///
    /// The queue is **every** render of the document, in the order the
    /// document holds them. The facts of a render — the frames it
    /// covers, the size of its pictures and the first file it would
    /// write — are **derived**.
    film.render.get {
        area: "film",
        layer: "film",
        icon: "list",
        params: {
            /// The render that is read. The queue is read either way.
            render: Option<NodeRef>,
        },
        run: {
            let id = "film.render.get".to_string();
            let queue: Vec<Json> = session
                .document()
                .walk()
                .filter(|node| node.kind == "film.render")
                .map(|node| facts_of(session, node))
                .collect();
            let one = match &self.render {
                Some(render) => {
                    let node = the_render(session, &id, render.0)?;
                    Some(facts_of(session, node))
                }
                None => None,
            };
            let count = queue.len();
            Ok(Outcome::new(format!("{count} render(s) in the queue")).with_data(json!({
                "queue": queue,
                "render": one,
                "formats": FORMATS,
            })))

        }
    }

    /// Take a render **out** of the queue.
    ///
    /// The node goes, and with it the job it held.
    film.render.remove {
        area: "film",
        layer: "film",
        icon: "minus",
        mutates,
        undoable,
        params: {
            /// The render that is taken out.
            render: NodeRef,
        },
        run: {
            let id = "film.render.remove".to_string();
            let render = self.render.0;
            the_render(session, &id, render)?;
            let node = session.document_mut()?.take_node(render);
            let name = node.map(|node| node.name).unwrap_or_default();
            Ok(Outcome::changed(format!("the render `{name}` is out of the queue"))
                .with_data(json!({ "render": render })))

        }
    }

    /// The **formats** the tree writes.
    ///
    /// The tree's rasteriser writes a **PNG** and nothing else, so
    /// `png` is the one format. Every other format is **refused by
    /// name** when it is asked for.
    film.render.formats {
        area: "film",
        layer: "film",
        icon: "list",
        params: {
        },
        run: {
            let id = "film.render.formats".to_string();
            let _ = id;
            Ok(Outcome::new(format!("the tree writes {} format", FORMATS.len())).with_data(json!({
                "formats": FORMATS,
                "refused": REFUSED_FORMATS,
            })))

        }
    }
}
