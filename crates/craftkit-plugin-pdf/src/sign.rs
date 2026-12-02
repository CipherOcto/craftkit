//! A document can be **signed**, and the signature is a thing the
//! battery can read back.
//!
//! The tree has **no key** and no certificate, and it will not pretend
//! to have one: what the tree writes is a **digest** of the bytes the
//! signature covers, and it says so — the `/SubFilter` of the
//! signature is the tree's own.
//!
//! # The rules
//!
//! - **A signature is a digest of the bytes it covers.** The file is
//!   written with a **placeholder** where the digest goes, the bytes
//!   the placeholder covers are left out of the digest, and the digest
//!   is written in its place. The `/ByteRange` says which bytes they
//!   are.
//! - **The file that is signed is the file that is written.** The
//!   digest is of the file the tree writes, and the tree writes the
//!   file again with the digest in it — and the file is the same size,
//!   because the digest is as long as the placeholder it replaces.
//! - **A document that cannot be signed is refused.** A field that is
//!   not a signature field has nothing to sign, and a file whose
//!   placeholder the tree cannot find is not signed with nothing.
//! - **The signature is read back as it was written.** The rule that
//!   reads the signatures of a file is the rule of
//!   [`crate::signatures`], and it is written once.
//!
//! # What the port found
//!
//! - **The upstream signs with a certificate**: it takes a key and a
//!   certificate, and the signature is a PKCS#7 detached signature that
//!   a reader can check against the certificate. Here the signature is
//!   a **digest**: the tree has no key, and a signature that says it
//!   was made with a key the tree does not have would be a lie.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, NodeRef, Outcome, Text};

/// The name of the command, in the messages.
const COMMAND: &str = "pdf.sign";

/// The **sub-filter** of the tree's own signature.
///
/// It says what the signature is: a digest of the bytes it covers, and
/// not a signature made with a key.
const SUB_FILTER: &str = "craftkit.digest.sha256";

/// The **placeholder** the digest is written in: as many characters as
/// the digest has, and a text the tree can find in the file it wrote.
fn placeholder() -> String {
    let mut out = String::from("craftkit-digest-");
    while out.chars().count() < 64 {
        out.push('0');
    }
    out
}

/// The **signature dictionary** of the tree's own signature.
fn signature_of(contents: &str, byte_range: [u64; 4], name: Option<&str>, time: Option<&str>) -> Json {
    let mut entries: Vec<(String, Json)> = vec![
        ("Type".to_string(), Json::String("Sig".to_string())),
        ("SubFilter".to_string(), Json::String(SUB_FILTER.to_string())),
        ("ByteRange".to_string(), json!(byte_range)),
        ("Contents".to_string(), json!({ "string": contents })),
    ];
    if let Some(name) = name {
        entries.push(("Name".to_string(), json!({ "string": name })));
    }
    if let Some(time) = time {
        entries.push(("M".to_string(), json!({ "string": time })));
    }
    json!({ "entries": entries.iter().map(|(key, value)| json!([key, value])).collect::<Vec<Json>>() })
}

/// Whether a node is a **signature field**: a field of the kind `Sig`.
fn is_a_signature_field(node: &craftkit_sdk::Node) -> bool {
    crate::entries_of(&node.data).iter().any(|(key, value)| key == "FT" && value.as_str() == Some("Sig"))
}

/// The **place** of the placeholder in the file: the offset it begins
/// at, and the offset it ends at.
///
/// `None` when the placeholder is not in the file, and `None` when it
/// is in it twice: the tree does not guess which one is the signature.
fn place_of(file: &[u8], placeholder: &[u8]) -> Option<(usize, usize)> {
    let first = file.windows(placeholder.len()).position(|window| window == placeholder)?;
    if file[first + placeholder.len()..].windows(placeholder.len()).any(|w| w == placeholder) {
        return None;
    }
    Some((first, first + placeholder.len()))
}

/// The **digest** of the bytes the signature covers: the bytes before
/// the placeholder and the bytes after it.
fn digest_of(file: &[u8], from: usize, to: usize) -> [u8; 32] {
    let mut message: Vec<u8> = Vec::with_capacity(file.len());
    message.extend_from_slice(&file[..from]);
    message.extend_from_slice(&file[to..]);
    crate::sha2::sha256(&message)
}

/// The **hex** of the digest: a byte is two characters.
fn hex_of(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

commands! {
    /// **Sign** a document, and write the signed file.
    ///
    /// The signature is a **digest** of the bytes it covers: the tree
    /// has no key and no certificate, and it says so — the
    /// `/SubFilter` of the signature is the tree's own.
    ///
    /// The **field** is the signature field that is signed, and the
    /// **path** is where the signed file is written. What is signed is
    /// the file the tree writes, and the tree writes it again with the
    /// digest in it.
    ///
    /// The **name** is the name of the signer, and the **time** is
    /// when the document was signed.
    pdf.sign {
        area: "pdf",
        layer: "pdf",
        icon: "check",
        mutates,
        undoable,
        params: {
            /// The signature field that is signed.
            field: NodeRef,
            /// Where the signed file is written.
            path: Text,
            /// The name of the signer.
            name: Option<Text>,
            /// When the document was signed.
            time: Option<Text>,
        },
        run: {
            let id = COMMAND.to_string();
            let path = self.path.0.trim().to_string();
            if path.is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: "a file has a path".to_string(),
                });
            }
            // The **field**: it has to be a signature field, or there is
            // nothing to sign.
            let Some(field) = session.document().node(self.field.0) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("there is no node `{}` in the document", self.field.0),
                });
            };
            if !is_a_signature_field(field) {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the node `{}` is not a signature field", self.field.0),
                });
            }
            let name = self.name.as_ref().map(|name| name.0.trim().to_string());
            let time = self.time.as_ref().map(|time| time.0.trim().to_string());
            // The **placeholder**: the digest is as long as it is, and
            // the file is the same size with the digest in it.
            let placeholder = placeholder();
            let digest_length = placeholder.chars().count();
            // The **signature** of the field, with the placeholder in
            // it: the file is written, and the bytes it covers are
            // known.
            let written = session.document_mut()?.node_mut(self.field.0).ok_or_else(|| {
                EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{}` in the document", self.field.0),
                }
            })?;
            written.data = crate::with_entry(
                &written.data,
                "V",
                signature_of(&placeholder, [0, 0, 0, 0], name.as_deref(), time.as_deref()),
            );
            let (file, _root) = crate::the_file(session.document(), None, COMMAND)?;
            let Some((from, to)) = place_of(&file, placeholder.as_bytes()) else {
                return Err(EngineError::Failed {
                    id,
                    message: "the tree cannot find its own placeholder in the file it wrote".to_string(),
                });
            };
            // The **digest** of the bytes the signature covers.
            let digest = digest_of(&file, from, to);
            let hex = hex_of(&digest);
            if hex.chars().count() != digest_length {
                return Err(EngineError::Failed {
                    id,
                    message: "the digest is not as long as the placeholder it replaces".to_string(),
                });
            }
            let byte_range = [0u64, from as u64, to as u64, file.len() as u64];
            // The **signature** of the field, with the digest in it.
            let written = session.document_mut()?.node_mut(self.field.0).ok_or_else(|| {
                EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{}` in the document", self.field.0),
                }
            })?;
            written.data = crate::with_entry(
                &written.data,
                "V",
                signature_of(&hex, byte_range, name.as_deref(), time.as_deref()),
            );
            // The **file** is written again, with the digest in it.
            let (file, _root) = crate::the_file(session.document(), None, COMMAND)?;
            std::fs::write(&path, &file).map_err(|error| EngineError::Failed {
                id: id.clone(),
                message: format!("the file cannot be written to `{path}`: {error}"),
            })?;
            Ok(Outcome::changed(format!("signed the document, and wrote `{path}`")).with_data(json!({
                "field": self.field.0,
                "path": path,
                "byte_range": byte_range,
                "digest": hex,
                "sub_filter": SUB_FILTER,
                "bytes": file.len(),
            })))
        }
    }
}
