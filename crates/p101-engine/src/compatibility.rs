//! Whether our layouts also fit a client that is newer than the supported build.
//!
//! The signatures find most places anew in each build, but the offsets in the engine's classes and most slots are
//! written out as numbers. So before we touch an unknown build, we compare with the supported one what the tests
//! compare between the saved images: the instructions of all functions that we use, the vtables, and the code that reads
//! the fields with a written offset. If anything differs, we stay off.

use crate::{
    Engine, ResolveError,
    abi::Node,
    code::{Code, Signature},
    image::{Image, SectionKind},
};
use iced_x86::{Code as Opcode, Decoder, DecoderOptions};
#[cfg(test)]
use std::collections::BTreeSet;
use std::collections::HashSet;

/// What an unknown build is compared with. A test writes the file from the image of the supported build.
const FINGERPRINT: &str = include_str!("compatibility/fingerprint.txt");

/// Functions with other instructions in an older build although they do the same: one has other
/// registers, and a table of addresses ends the other.
const OTHER_CODE: [&str; 2] = ["node.set_child_at", "renderer.draw_mesh"];
/// How many of their first instructions are compared all the same.
const SAME_START: usize = 13;
/// No function of the client that we use is nearly as long.
const MAX_INSTRUCTIONS: usize = 100_000;

/// The slot of what the game calls before a walk. Our own walks leave it out, because it does nothing.
const BEFORE_WALK_SLOT: u32 = 0x18;

/// Finds the engine in a build that we do not know, or says what differs from the supported one.
pub(crate) fn resolve(image: &Image) -> Result<Engine, String> {
    let signatures = [Engine::signatures(), compared_code()].concat();
    let code = Code::scan(image, &signatures).map_err(|error| match error {
        ResolveError::Signatures(errors) => {
            format!(
                "{} signatures do not fit, first {}",
                errors.len(),
                errors[0].name
            )
        }
        error => error.to_string(),
    })?;
    let engine = Engine::find(&code).map_err(|error| error.to_string())?;
    let lines = engine_lines(&engine);
    let loaded_rvas = loaded_rvas(image);
    if let Some(line) = lines
        .iter()
        .find(|line| !has_vtables(line, image, &loaded_rvas))
    {
        return Err(format!("another vtable: {line}"));
    }
    let functions = lines.iter().flat_map(|line| function_lines(line, image));
    let expected = FINGERPRINT.lines().filter(|line| line.starts_with("code "));
    if let Some((found, _)) = functions
        .clone()
        .zip(expected.clone())
        .find(|(found, expected)| found != expected)
    {
        return Err(format!("other instructions: {found}"));
    }
    if functions.count() != expected.count() {
        return Err("another number of functions".into());
    }
    check_walks(&engine, image)?;
    Ok(engine)
}

/// The copies of a node's vtable have to hold all of its methods, and nothing may happen before a walk.
fn check_walks(engine: &Engine, image: &Image) -> Result<(), String> {
    let rva = |address: usize| image.rva(address as u64).unwrap_or_default();
    let node = rva(engine.node.vtable.address().addr());
    let slots = (node..).step_by(8);
    let methods = slots.take_while(|&slot| image.function_at(slot).is_some());
    if methods.count() != Node::METHOD_COUNT {
        return Err("another number of methods of a node".into());
    }
    let update_process = rva(engine.update_process.start_jobs.vtable().addr());
    let method = image.function_at(update_process + BEFORE_WALK_SLOT);
    if method.and_then(|method| image.read(method, 3)) != Some(&[0xc2, 0, 0]) {
        return Err("the game does something before a walk".into());
    }
    Ok(())
}

/// Returns the code that uses the offsets which we write out. All builds must have the same.
pub(crate) fn compared_code() -> Vec<Signature> {
    let lines = FINGERPRINT.lines();
    let lines = lines.filter_map(|line| line.strip_prefix("bytes ")?.split_once(": "));
    lines
        .map(|(name, bytes)| Signature { name, bytes })
        .collect()
}

/// Lists where the fields and the functions are, one in each line. A method has its slot, its function
/// and its vtables: `body.update +0x90 is code at 0x19fcb30 in 0x2d7f480`.
pub(crate) fn engine_lines(engine: &Engine) -> Vec<String> {
    let mut groups = Vec::new();
    let mut lines = Vec::new();
    for line in format!("{engine:#?}").lines() {
        let line = line.trim().trim_end_matches(',');
        let (name, value) = line.split_once(": ").unwrap_or(("", line));
        if value.ends_with(['{', '[']) {
            groups.push(name.to_owned());
        } else if value.ends_with(['}', ']']) {
            groups.pop();
        } else {
            let mut names = groups.clone();
            names.push(name.to_owned());
            let names = names.join(".");
            lines.push(format!("{} {value}", names.trim_matches('.')));
        }
    }
    lines
}

/// Like [`engine_lines`], but also with the places of the signatures.
#[cfg(test)]
pub(crate) fn listing(engine: &Engine, code: &Code<'_>) -> Vec<String> {
    let places = code.signatures.iter();
    let places = places.map(|(signature, rva)| format!("{} at {rva:#x}", signature.name));
    let mut lines = engine_lines(engine);
    lines.extend(BTreeSet::from_iter(places));
    lines
}

/// Returns the numbers behind a text in a line of a listing, up to the next word.
fn numbers_after<'a>(text: &str, line: &'a str) -> impl Iterator<Item = u64> + use<'a> {
    let numbers = line.split_once(text).map_or("", |(_, numbers)| numbers);
    let words = numbers.split(' ').map_while(|word| word.strip_prefix("0x"));
    words.map_while(|word| u64::from_str_radix(word, 16).ok())
}

/// Returns the RVAs of the vtables that a line names.
fn vtables_in(line: &str, image: &Image) -> Vec<u32> {
    let numbers = [" in ", "vtable at "].map(|text| numbers_after(text, line));
    let addresses = numbers.into_iter().flatten();
    addresses.filter_map(|address| image.rva(address)).collect()
}

/// Returns the function that a line names, and the first one of its first vtable.
pub(crate) fn functions_in(line: &str, image: &Image) -> Vec<u32> {
    let addresses = numbers_after("code at ", line);
    let mut functions: Vec<_> = addresses.filter_map(|address| image.rva(address)).collect();
    let vtable = vtables_in(line, image).first().copied();
    functions.extend(vtable.and_then(|vtable| image.function_at(vtable)));
    functions
}

/// Returns whether each vtable in a line is where the code loads one, and holds the function in its
/// slot and other functions before it.
pub(crate) fn has_vtables(line: &str, image: &Image, loaded_rvas: &HashSet<u32>) -> bool {
    let slot = numbers_after(" +", line).next().unwrap_or_default() as u32;
    let function = functions_in(line, image).first().copied();
    vtables_in(line, image).into_iter().all(|vtable| {
        let mut slots = (vtable..=vtable + slot).step_by(8);
        loaded_rvas.contains(&vtable)
            && slots.all(|slot| image.function_at(slot).is_some())
            && image.function_at(vtable + slot) == function
    })
}

/// Returns the RVAs that a `lea` of the code loads. Each vtable is among them, because the
/// constructors of its class load it.
pub(crate) fn loaded_rvas(image: &Image) -> HashSet<u32> {
    let mut rvas = HashSet::new();
    for (section, code) in image.sections(SectionKind::Code) {
        for (rva, bytes) in (section..).zip(code.array_windows::<7>()) {
            if let [0x48 | 0x4c, 0x8d, operands, distance @ ..] = *bytes
                && operands & 0xc7 == 0x05
            {
                rvas.insert((rva + 7).wrapping_add_signed(i32::from_le_bytes(distance)));
            }
        }
    }
    rvas
}

/// Returns the opcodes of a function, which ends where `int3` fills it up to a multiple of 16.
pub(crate) fn opcodes(image: &Image, rva: u32) -> Vec<Opcode> {
    let size = image.size().saturating_sub(rva) as usize;
    let code = image.read(rva, size).unwrap_or_default();
    let is_end = |ip: usize| {
        let end = ip.next_multiple_of(16).min(code.len());
        let padding = &code[ip..end];
        !padding.is_empty() && padding.iter().all(|&byte| byte == 0xcc)
    };
    let decoder = Decoder::with_ip(64, code, 0, DecoderOptions::NONE);
    let function = decoder
        .into_iter()
        .take(MAX_INSTRUCTIONS)
        .take_while(|it| !is_end(it.ip() as usize));
    function.map(|it| it.code()).collect()
}

/// Returns the instructions of the functions in a line, as far as they have to be the same in all builds.
pub(crate) fn compared_opcodes(line: &str, image: &Image) -> Vec<Vec<Opcode>> {
    let functions = functions_in(line, image).into_iter();
    let mut code: Vec<_> = functions.map(|rva| opcodes(image, rva)).collect();
    if OTHER_CODE.contains(&name_of(line)) {
        code[0].truncate(SAME_START);
    }
    code
}

fn name_of(line: &str) -> &str {
    line.split_once(' ').map_or(line, |(name, _)| name)
}

/// Returns a line of the fingerprint for each function that a line names, with the number and the hash of its
/// instructions.
fn function_lines(line: &str, image: &Image) -> Vec<String> {
    let name = name_of(line);
    let functions = compared_opcodes(line, image).into_iter();
    functions
        .map(|code| format!("code {name}: {} {:016x}", code.len(), hash(&code)))
        .collect()
}

/// FNV-1a. The hasher of the standard library may change with the compiler.
fn hash(code: &[Opcode]) -> u64 {
    let bytes = code.iter().flat_map(|&code| (code as u16).to_le_bytes());
    bytes.fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
    })
}

/// Returns the text of the file, from the supported build and the code that all builds must have.
#[cfg(test)]
pub(crate) fn fingerprint(image: &Image, engine: &Engine, compared: &[Signature]) -> String {
    let lines = engine_lines(engine);
    let functions = lines.iter().flat_map(|line| function_lines(line, image));
    let compared = compared.iter();
    let compared = compared.map(|it| format!("bytes {}: {}", name_of(it.name), it.bytes));
    functions.chain(compared).map(|line| line + "\n").collect()
}
