//! Pictures in the chat (D14-D16), kept in `<data>/images/` under a name made from their content:
//! what a person pasted (the agent gets it in the message and as this file's path), what an agent
//! read (the CLI's events carry the data; the chat keeps a name instead), and what an agent shows
//! (`show_images`: copied here, so the chat still has it when the file is gone). The window asks
//! for one by its name alone.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

/// The largest picture a message may carry: the API refuses larger ones, and a refused picture
/// would stay in the conversation and fail every later turn.
pub const PASTE_BYTES: usize = 5 * 1024 * 1024;
/// The largest file `show_images` takes.
pub const SHOWN_BYTES: u64 = 20 * 1024 * 1024;
/// Pictures in one message or one showing.
pub const MOST: usize = 24;
/// Starts the line that tells the agent where a pasted picture was saved (the window hides it:
/// keep `PASTED` in `ui/pictures.ts` the same).
pub const PASTED: &str = "[Pasted picture saved at ";
/// Starts the line of `show_images`' answer that names what the chat shows (`ui/pictures.ts`).
pub const GALLERY: &str = "ember-gallery ";

const TYPES: [(&str, &str); 6] = [("png", "image/png"), ("jpg", "image/jpeg"), ("gif", "image/gif"), ("webp", "image/webp"), ("bmp", "image/bmp"), ("svg", "image/svg+xml")];

/// A picture as the window sends a pasted one: its type and its bytes in base64.
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pasted {
    pub media_type: String,
    pub data: String,
}

fn ext_of_type(media: &str) -> Option<&'static str> {
    TYPES.iter().find(|(_, m)| *m == media).map(|(e, _)| *e)
}

fn ext_of_path(path: &Path) -> Option<&'static str> {
    let e = path.extension()?.to_str()?.to_ascii_lowercase();
    let e = if e == "jpeg" { "jpg".to_string() } else { e };
    TYPES.iter().find(|(x, _)| *x == e).map(|(x, _)| *x)
}

/// Saves the bytes, once, and returns the name.
fn put(store: &Path, bytes: &[u8], ext: &str) -> std::io::Result<String> {
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    let name = format!("{:016x}-{}.{ext}", h.finish(), bytes.len());
    let path = store.join(&name);
    if !path.is_file() {
        std::fs::create_dir_all(store)?;
        std::fs::write(path, bytes)?;
    }
    Ok(name)
}

/// Saves a picture an event carries (`source: {type: "base64", …}`); None when it isn't one.
pub fn put_source(store: &Path, source: &Value) -> Option<String> {
    let ext = ext_of_type(source["media_type"].as_str()?)?;
    let bytes = STANDARD.decode(source["data"].as_str()?).ok()?;
    put(store, &bytes, ext).ok()
}

/// Saves the pasted pictures and returns the message's content: the text, then each picture with
/// the line that says where its file is.
pub fn message_blocks(store: &Path, text: &str, pasted: &[Pasted]) -> anyhow::Result<Vec<Value>> {
    if pasted.len() > MOST {
        anyhow::bail!("at most {MOST} pictures in one message");
    }
    let mut checked = vec![];
    for p in pasted {
        // The API takes these four only.
        let ext = ext_of_type(&p.media_type)
            .filter(|e| ["png", "jpg", "gif", "webp"].contains(e))
            .ok_or_else(|| anyhow::anyhow!("a {} picture can't be sent (png, jpeg, gif or webp)", p.media_type))?;
        let bytes = STANDARD.decode(&p.data).map_err(|_| anyhow::anyhow!("the pasted picture can't be read"))?;
        if bytes.is_empty() || bytes.len() > PASTE_BYTES {
            anyhow::bail!("a pasted picture must be under {} MB", PASTE_BYTES / 1024 / 1024);
        }
        checked.push((p, ext, bytes));
    }
    let mut out = vec![];
    if !text.trim().is_empty() {
        out.push(json!({ "type": "text", "text": text }));
    }
    for (p, ext, bytes) in checked {
        let name = put(store, &bytes, ext)?;
        out.push(json!({ "type": "image", "source": { "type": "base64", "media_type": p.media_type, "data": p.data } }));
        out.push(json!({ "type": "text", "text": format!("{PASTED}{}]", store.join(name).display()) }));
    }
    Ok(out)
}

/// `show_images`: copies the files here and answers with the line the chat draws them from.
/// A relative path is from the thread's folder `cwd`. All of them or none.
pub fn show(store: &Path, cwd: &Path, args: &Value) -> anyhow::Result<String> {
    let list = args["images"].as_array().filter(|l| !l.is_empty()).ok_or_else(|| anyhow::anyhow!("images is required: [{{\"path\": …, \"caption\": …}}]"))?;
    if list.len() > MOST {
        anyhow::bail!("at most {MOST} pictures at once");
    }
    let mut checked = vec![];
    for item in list {
        let given = item.as_str().or_else(|| item["path"].as_str()).map(str::trim).filter(|p| !p.is_empty()).ok_or_else(|| anyhow::anyhow!("every picture needs a path"))?;
        let path = if Path::new(given).is_absolute() { PathBuf::from(given) } else { cwd.join(given) };
        let ext = ext_of_path(&path).ok_or_else(|| anyhow::anyhow!("{given} is not a picture (png, jpg, gif, webp, bmp or svg)"))?;
        let size = std::fs::metadata(&path).ok().filter(|m| m.is_file()).map(|m| m.len()).ok_or_else(|| anyhow::anyhow!("no file {}", path.display()))?;
        if size > SHOWN_BYTES {
            anyhow::bail!("{given} is over {} MB: save a smaller copy and show that", SHOWN_BYTES / 1024 / 1024);
        }
        let file_name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        checked.push((std::fs::read(&path)?, ext, file_name, item["caption"].as_str().unwrap_or("").to_string()));
    }
    let mut shown = vec![];
    for (bytes, ext, file_name, caption) in checked {
        shown.push(json!({ "file": put(store, &bytes, ext)?, "name": file_name, "caption": caption }));
    }
    let title = args["title"].as_str().unwrap_or("");
    let n = shown.len();
    Ok(format!("Shown to the person in the chat: {n} picture{}.\n{GALLERY}{}", if n == 1 { "" } else { "s" }, json!({ "title": title, "images": shown })))
}

/// A kept picture as a `data:` address. The name is a bare file name of the store, nothing else.
pub fn data_url(store: &Path, name: &str) -> anyhow::Result<String> {
    let plain = !name.is_empty() && !name.starts_with('.') && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.');
    let ext = ext_of_path(Path::new(name)).filter(|_| plain).ok_or_else(|| anyhow::anyhow!("no picture {name}"))?;
    let bytes = std::fs::read(store.join(name)).map_err(|_| anyhow::anyhow!("the picture {name} is gone"))?;
    let media = TYPES.iter().find(|(e, _)| *e == ext).map(|(_, m)| *m).unwrap_or_default();
    Ok(format!("data:{media};base64,{}", STANDARD.encode(bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pasted(bytes: &[u8]) -> Pasted {
        Pasted { media_type: "image/png".into(), data: STANDARD.encode(bytes) }
    }

    #[test]
    fn a_pasted_picture_goes_with_the_text_and_its_files_path() {
        let d = tempfile::tempdir().unwrap();
        let blocks = message_blocks(d.path(), "look", &[pasted(b"one")]).unwrap();
        assert_eq!(blocks[0]["text"], "look");
        assert_eq!(blocks[1]["type"], "image");
        assert_eq!(blocks[1]["source"]["data"], STANDARD.encode(b"one"));
        let line = blocks[2]["text"].as_str().unwrap();
        let path = line.strip_prefix(PASTED).unwrap().strip_suffix(']').unwrap();
        assert_eq!(std::fs::read(path).unwrap(), b"one");
        // A picture alone: no empty text block.
        assert_eq!(message_blocks(d.path(), "  ", &[pasted(b"one")]).unwrap().len(), 2);
        let other = Pasted { media_type: "image/svg+xml".into(), data: "AAAA".into() };
        assert!(message_blocks(d.path(), "x", &[other]).is_err());
        assert!(message_blocks(d.path(), "x", &[pasted(&vec![0; PASTE_BYTES + 1])]).is_err());
    }

    #[test]
    fn show_copies_the_files_and_refuses_what_is_not_a_picture() {
        let d = tempfile::tempdir().unwrap();
        let (store, cwd) = (d.path().join("images"), d.path().join("work"));
        std::fs::create_dir_all(&cwd).unwrap();
        std::fs::write(cwd.join("a.PNG"), b"aaa").unwrap();
        std::fs::write(cwd.join("b.jpeg"), b"bbb").unwrap();
        std::fs::write(cwd.join("n.txt"), b"no").unwrap();
        let abs = cwd.join("b.jpeg").to_string_lossy().into_owned();
        let out = show(&store, &cwd, &json!({ "title": "Two", "images": [{ "path": "a.PNG", "caption": "first" }, { "path": abs }] })).unwrap();
        let line = out.lines().find_map(|l| l.strip_prefix(GALLERY)).unwrap();
        let g: Value = serde_json::from_str(line).unwrap();
        assert_eq!((g["title"].as_str(), g["images"][0]["caption"].as_str(), g["images"][1]["name"].as_str()), (Some("Two"), Some("first"), Some("b.jpeg")));
        std::fs::remove_dir_all(&cwd).unwrap();
        let first = g["images"][0]["file"].as_str().unwrap();
        assert_eq!(data_url(&store, first).unwrap(), format!("data:image/png;base64,{}", STANDARD.encode(b"aaa")), "kept after the file is gone");
        std::fs::create_dir_all(&cwd).unwrap();
        std::fs::write(cwd.join("n.txt"), b"no").unwrap();
        for bad in [json!({}), json!({ "images": [] }), json!({ "images": [{ "path": "n.txt" }] }), json!({ "images": [{ "path": "gone.png" }] })] {
            assert!(show(&store, &cwd, &bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn only_a_bare_name_of_the_store_can_be_asked_for() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("secret.png"), b"s").unwrap();
        let store = d.path().join("images");
        std::fs::create_dir_all(&store).unwrap();
        for bad in ["../secret.png", "..\\secret.png", "C:\\x.png", "", ".png", "a.txt"] {
            assert!(data_url(&store, bad).is_err(), "{bad}");
        }
    }
}
