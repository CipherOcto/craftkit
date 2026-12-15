//! The **function table** — what the layer does, and what it expects.

use craftkit_a2ui::functions;
use craftkit_a2ui::serde_json::json;

/// The **five** local functions are the layer's own commands.
#[test]
fn the_five_local_functions_are_the_layers_own_commands() {
    assert_eq!(functions::LOCAL.len(), 5);
    for function in functions::LOCAL {
        let command = functions::command_of(function.name).expect("the command is there");
        assert_ne!(command, function.name, "the key and the value are never the same string");
        assert!(command.starts_with("a2ui."), "and the command is craftkit's: {command}");
    }
}

/// The agent-side functions are **fourteen**, and the layer implements
/// none of them.
#[test]
fn the_agent_side_functions_are_the_ones_the_layer_expects() {
    assert_eq!(functions::AGENT_SIDE.len(), 14);
    for function in functions::AGENT_SIDE {
        assert_eq!(function.kind, functions::Kind::Agent);
        assert!(functions::command_of(function.name).is_none(), "the layer does not implement it");
    }
}

/// A name that is in neither is **refused**.
#[test]
fn a_name_that_is_in_neither_is_refused() {
    assert!(functions::by_name("surfaceApply").is_some(), "a local one is there");
    assert!(functions::by_name("required").is_some(), "an agent-side one is there");
    assert!(functions::by_name("somethingElse").is_none(), "and an unknown one is not");
}

/// A **reserved** name is recognised, and it is refused.
#[test]
fn a_reserved_name_is_recognised() {
    assert!(functions::is_reserved("@index"));
    assert!(!functions::is_reserved("surfaceApply"));
    assert!(functions::by_name("@index").is_none(), "and the layer has no reserved function");
}

/// The declaration carries the `@call` envelope a2ui requires.
#[test]
fn the_declaration_carries_the_envelope() {
    let function = functions::by_name("surfaceApply").expect("the function is there");
    let declaration = functions::declaration(&function);
    assert_eq!(declaration["properties"]["@call"], json!({ "const": "surfaceApply" }));
    assert_eq!(declaration["required"], json!(["@call"]));
    assert!(declaration["returnType"].is_string(), "and it says what it returns");
    // The keyword that refuses an unknown property belongs to a
    // **schema**: the `args` are a schema and carry it, and the
    // declaration — an instance — carries none.
    assert_eq!(declaration["properties"]["args"]["unevaluatedProperties"], json!(false));
    assert!(declaration.get("unevaluatedProperties").is_none(), "and the instance carries none");
}

/// Every declared function says **who may call it**.
///
/// A function that does not say is the renderer's alone, and the layer
/// says: the local ones are the renderer's and the agent's, and the
/// agent-side ones are the agent's.
#[test]
fn every_function_says_who_may_call_it() {
    for function in craftkit_a2ui::functions::all() {
        // The plan's own table: **both** kinds are `rendererOnly` — the
        // value that lets the renderer dispatch the call and forbids the
        // agent from calling it back.
        let allowed = "rendererOnly";
        assert_eq!(function.allowed_callers, allowed, "{} says who may call it", function.name);
        let declared = craftkit_a2ui::functions::declaration(&function);
        assert_eq!(declared["allowedCallers"], json!(allowed), "{} declares it", function.name);
    }
}

/// The **arguments** of a function are written down, in the a2ui
/// spelling and in craftkit's.
///
/// An agent that follows the catalogue can then call a function: the
/// catalogue says which arguments it takes, and the table says which
/// craftkit parameter each one is.
#[test]
fn the_arguments_are_written_down() {
    let args = functions::arguments_of("surfaceCreate").expect("the function has arguments");
    assert_eq!(args, &[("surfaceId", "surface_id")]);
    let args = functions::arguments_of("surfaceApply").expect("the function has arguments");
    assert_eq!(args, &[("surfaceId", "surface_id"), ("components", "components")]);
    // And the **declaration** says them.
    let declared = functions::declaration(&functions::LOCAL[1]);
    assert_eq!(declared["properties"]["args"]["properties"]["surfaceId"], json!({}));
    assert_eq!(declared["properties"]["args"]["properties"]["components"], json!({}));
}

/// A **call** carries the nested `callFunction`, its `catalogId` and its
/// `functionCallId`.
#[test]
fn a_call_carries_the_nested_call_function_catalog_id_and_function_call_id() {
    let payload = json!({
        "surfaceId": "s2",
        "functionCallId": "call-1",
        "callFunction": {
            "@call": "dataSet",
            "catalogId": craftkit_a2ui::catalog::CATALOG_ID,
            "args": { "surfaceId": "s2", "path": "/pressed", "value": true },
        },
    });
    let call = functions::call(&payload).expect("the call is read");
    assert_eq!(call.function_call_id, "call-1");
    assert_eq!(call.catalog_id, craftkit_a2ui::catalog::CATALOG_ID);
    assert_eq!(call.name, "dataSet");
    assert_eq!(call.surface_id.as_deref(), Some("s2"));
    assert_eq!(call.args["path"], json!("/pressed"));
    // And the JSON it writes carries the same nested shape.
    let written = call.json();
    assert_eq!(written["functionCallId"], json!("call-1"));
    assert_eq!(written["functionCallId"], json!(call.function_call_id));
    assert_eq!(written["callFunction"]["@call"], json!("dataSet"));
    assert_eq!(written["callFunction"]["catalogId"], json!(craftkit_a2ui::catalog::CATALOG_ID));
    assert_eq!(written["callFunction"]["args"]["value"], json!(true));
    assert_eq!(functions::call(&written), Ok(call), "the shape reads back as it was written");
}

/// A call **without a `functionCallId`** is refused, and so is one that
/// leaves out the nested `callFunction`, its `catalogId` or its `@call`.
#[test]
fn a_call_without_a_function_call_id_is_refused() {
    let catalog = craftkit_a2ui::catalog::CATALOG_ID;
    let no_id = json!({
        "callFunction": { "@call": "dataSet", "catalogId": catalog },
    });
    let error = functions::call(&no_id).expect_err("the call is refused");
    assert!(error.contains("functionCallId"), "{error}");
    // An **empty** id is not an id.
    let empty_id = json!({
        "functionCallId": "",
        "callFunction": { "@call": "dataSet", "catalogId": catalog },
    });
    let error = functions::call(&empty_id).expect_err("the call is refused");
    assert!(error.contains("functionCallId"), "{error}");
    // There is **no** nested `callFunction`.
    let no_call = json!({ "functionCallId": "call-1" });
    let error = functions::call(&no_call).expect_err("the call is refused");
    assert!(error.contains("callFunction"), "{error}");
    // There is **no** `catalogId` in the nested call.
    let no_catalog = json!({
        "functionCallId": "call-1",
        "callFunction": { "@call": "dataSet" },
    });
    let error = functions::call(&no_catalog).expect_err("the call is refused");
    assert!(error.contains("catalogId"), "{error}");
    // A catalogue the layer does not serve is refused by name.
    let another = json!({
        "functionCallId": "call-1",
        "callFunction": { "@call": "dataSet", "catalogId": "https://example.com/other.json" },
    });
    let error = functions::call(&another).expect_err("the call is refused");
    assert!(error.contains("https://example.com/other.json"), "{error}");
    assert!(error.contains(catalog), "and it names the one the layer serves: {error}");
    // There is **no** `@call` in the nested call.
    let no_name = json!({
        "functionCallId": "call-1",
        "callFunction": { "catalogId": catalog },
    });
    let error = functions::call(&no_name).expect_err("the call is refused");
    assert!(error.contains("@call"), "{error}");
    // A reserved name, an unknown name and a bad `args` are refused too.
    let reserved = json!({
        "functionCallId": "call-1",
        "callFunction": { "@call": "@index", "catalogId": catalog },
    });
    let error = functions::call(&reserved).expect_err("the call is refused");
    assert!(error.contains("reserved"), "{error}");
    let unknown = json!({
        "functionCallId": "call-1",
        "callFunction": { "@call": "somethingElse", "catalogId": catalog },
    });
    let error = functions::call(&unknown).expect_err("the call is refused");
    assert!(error.contains("neither"), "{error}");
    let bad_args = json!({
        "functionCallId": "call-1",
        "callFunction": { "@call": "dataSet", "catalogId": catalog, "args": 7 },
    });
    let error = functions::call(&bad_args).expect_err("the call is refused");
    assert!(error.contains("not an object"), "{error}");
}

/// The **catalogue** publishes the same call shape the door reads.
#[test]
fn the_catalogue_publishes_the_shape_the_door_reads() {
    let call = functions::call(&json!({
        "functionCallId": "call-1",
        "callFunction": {
            "@call": "dataSet",
            "catalogId": craftkit_a2ui::catalog::CATALOG_ID,
            "args": { "surfaceId": "s2", "path": "/pressed", "value": true },
        },
    }))
    .expect("the call is read");
    let function = functions::by_name(&call.name).expect("the function is declared");
    let declaration = functions::declaration(&function);
    // The name the declaration answers to is the name the call names.
    assert_eq!(declaration["properties"]["@call"]["const"], json!(call.name));
    // The `args` the call carries are the `args` the declaration names.
    let declared_args = &declaration["properties"]["args"]["properties"];
    for argument in call.args.as_object().expect("the arguments are an object").keys() {
        assert!(declared_args.get(argument).is_some(), "the catalogue names `{argument}`");
    }
    // And every argument the table requires is required in both.
    let declared_required =
        declaration["properties"]["args"]["required"].as_array().expect("there is a required list").clone();
    for required in functions::required_of(&call.name).expect("the function has required arguments") {
        assert!(declared_required.contains(&json!(required)), "the catalogue requires `{required}`");
        assert!(call.args.get(*required).is_some(), "and the call carries `{required}`");
    }
    // The call's envelope is the `@call` alone; its `args` are optional at
    // the envelope and required only by the arguments that need them.
    assert_eq!(declaration["required"], json!(["@call"]));
}

/// Every **declaration** is a catalogue entry a2ui's own schema
/// accepts.
///
/// The keyword that refuses an unknown property belongs to a **schema**,
/// and a declaration is an **instance** — so the keyword is inside the
/// `args`, which are a schema, and nowhere else. An instance that
/// carries it is an entry the catalogue's own validator refuses.
#[test]
fn every_declaration_is_a_catalogue_entry_a2ui_accepts() {
    for function in functions::all() {
        let declaration = functions::declaration(&function);
        let name = function.name;
        // The **instance** carries no keyword.
        assert!(
            declaration.get("unevaluatedProperties").is_none(),
            "{name} carries a schema keyword in the instance"
        );
        // The **args** are a schema, and carry it.
        let args = &declaration["properties"]["args"];
        assert_eq!(args["unevaluatedProperties"], json!(false), "{name}");
        // The envelope is there: the `@call` const, and the required
        // list holding it.
        assert_eq!(declaration["properties"]["@call"]["const"], json!(name), "{name}");
        let required = declaration["required"].as_array().expect("there is a required list");
        assert!(required.contains(&json!("@call")), "{name}: {required:?}");
        // And every argument the table names is a property, and every
        // required argument is one of them.
        let properties = args["properties"].as_object().expect("there are properties");
        for (argument, _) in function.args {
            assert!(properties.contains_key(*argument), "{name} does not name `{argument}`");
        }
        let args_required = args.get("required").and_then(craftkit_a2ui::serde_json::Value::as_array);
        for argument in function.required {
            assert!(properties.contains_key(*argument), "{name} requires `{argument}`");
            if let Some(list) = args_required {
                assert!(list.contains(&json!(argument)), "{name} requires `{argument}`: {list:?}");
            }
        }
    }
}
