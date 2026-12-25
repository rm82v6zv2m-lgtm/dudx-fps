mod struct_layouts;

use crate::{
    Engine, ResolveError,
    abi::Node,
    code::{Code, Signature},
    compatibility::{self, compared_opcodes, functions_in, has_vtables, loaded_rvas},
    image::Image,
};
use std::{
    fs,
    path::{Path, PathBuf},
    thread,
};

/// The oldest build that our layouts have to fit, that of 20 Sep. After an update that moves a number
/// of ours they fit only the new one.
const OLDEST_BUILD: u32 = 0x6a97_21e9;

/// Returns the saved images that our layouts have to fit, the oldest first.
fn images_to_fit() -> Vec<Image> {
    let mut images = Image::all_saved();
    images.retain(|image| image.timestamp() >= OLDEST_BUILD);
    images
}

/// Returns what was found in an image, or panics with the build that lacks it.
fn found_in<T>(image: &Image, result: Result<T, ResolveError>) -> T {
    result.unwrap_or_else(|error| panic!("client build {:#x}: {error}", image.timestamp()))
}

/// Lists where the fields, the functions and the signatures are, one in each line.
fn listing(image: &Image) -> Vec<String> {
    let code = found_in(image, Code::scan(image, &Engine::signatures()));
    compatibility::listing(&found_in(image, Engine::find(&code)), &code)
}

fn listing_path(image: &Image) -> PathBuf {
    let name = format!("src/tests/{:08x}.txt", image.timestamp());
    [env!("CARGO_MANIFEST_DIR"), &name].iter().collect()
}

/// Writes a missing listing and fails, so that somebody compares it.
#[test]
#[ignore = "needs WIZ_DUMP_IMAGES"]
fn supported_build_matches_listing() {
    let mut image = Image::supported();
    image.rebase(0);
    let (lines, path) = (listing(&image), listing_path(&image));
    if !path.exists() {
        fs::write(&path, lines.join("\n") + "\n").unwrap();
        panic!("compare the new {} with the old one", path.display());
    }
    let expected = fs::read_to_string(&path).unwrap();
    assert!(
        lines.iter().eq(expected.lines()),
        "{} is out of date; delete it, run the test again and compare",
        path.display()
    );
}

/// An older build must also give what its own listing says, if it has one, but for the places of its
/// signatures.
#[test]
#[ignore = "needs WIZ_DUMP_IMAGES"]
fn all_builds_have_the_same_engine() {
    let images = images_to_fit();
    let newest = images.last().unwrap();
    let expected = listing(newest);
    let mut changes = String::new();
    for image in &images {
        let (build, lines) = (image.timestamp(), listing(image));
        let loaded_rvas = loaded_rvas(image);
        for (line, expected) in lines.iter().zip(&expected) {
            let mut report = |what: &str| {
                changes +=
                    &format!("{what} in {build:#x}:\n  {line}\n  {expected} in the newest\n");
            };
            if functions_in(line, image).iter().any(|rva| rva % 16 != 0) {
                report("no function begins there");
            }
            if compared_opcodes(line, image) != compared_opcodes(expected, newest) {
                report("other instructions");
            }
            if !has_vtables(line, image, &loaded_rvas) {
                report("a vtable that begins elsewhere or has another method in the slot");
            }
        }
        let path = listing_path(image);
        let old_listing = path.exists().then(|| fs::read_to_string(path).unwrap());
        for old in old_listing.iter().flat_map(|listing| listing.lines()) {
            if !old.starts_with("p101_engine::") && !lines.iter().any(|line| line == old) {
                changes += &format!("no longer found in {build:#x}: {old}\n");
            }
        }
    }
    assert!(changes.is_empty(), "{changes}");
}

/// The copies of a node's vtable have to hold all of its methods. And our own walks leave out what the
/// game calls before a walk, because it does nothing.
#[test]
#[ignore = "needs WIZ_DUMP_IMAGES"]
fn vtables_are_as_expected() {
    const BEFORE_WALK_SLOT: u32 = 0x18;
    for image in &images_to_fit() {
        let code = found_in(image, Code::scan(image, &Engine::signatures()));
        let engine = found_in(image, Engine::find(&code));
        let node = engine.node.vtable.address().addr() as u32;
        let slots = (node..).step_by(8);
        let methods = slots.take_while(|&slot| image.function_at(slot).is_some());
        assert_eq!(methods.count(), Node::METHOD_COUNT, "methods of a node");

        let update_process = engine.update_process.start_jobs.vtable().addr() as u32;
        let method = image.function_at(update_process + BEFORE_WALK_SLOT);
        let code = image.read(method.unwrap(), 3).unwrap();
        assert_eq!(code, [0xc2, 0, 0], "what the game calls before a walk");
    }
}

#[test]
#[ignore = "needs WIZ_DUMP_IMAGES"]
fn rejects_unknown_builds_and_unclear_signatures() {
    let error = Engine::resolve(&Image::all_saved()[0]).unwrap_err();
    assert!(matches!(error, ResolveError::UnknownBuild { .. }));

    let signatures = [
        ("missing", "48 8B 48 ?? CC C3 CC C3 CC C3"),
        ("common", "48 89 5C 24 ?? 57 48 83 EC 20"),
    ];
    let signatures = signatures.map(|(name, bytes)| Signature { name, bytes });
    let Err(ResolveError::Signatures(errors)) = Code::scan(&Image::supported(), &signatures) else {
        panic!("the scan accepts unclear signatures");
    };
    let counts = errors.iter().map(|error| (error.name, error.count.min(2)));
    assert!(counts.eq([("missing", 0), ("common", 2)]));
}

/// Writes a missing fingerprint and fails, because the crate has to be built again with it.
#[test]
#[ignore = "needs WIZ_DUMP_IMAGES"]
fn fingerprint_is_that_of_supported_build() {
    let mut image = Image::supported();
    image.rebase(0);
    let code = found_in(&image, Code::scan(&image, &Engine::signatures()));
    let engine = found_in(&image, Engine::find(&code));
    let compared = struct_layouts::compared_signatures(&image);
    let expected = compatibility::fingerprint(&image, &engine, &compared);
    let path = "src/compatibility/fingerprint.txt";
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    if fs::read_to_string(&path).unwrap() != expected {
        fs::write(&path, expected).unwrap();
        panic!("{} was out of date; run the test again", path.display());
    }
    let read = compatibility::compared_code();
    let read = read.iter().map(|signature| signature.bytes);
    assert!(read.eq(compared.iter().map(|signature| signature.bytes)));
}

/// An update that leaves our places alone changes the timestamp, and the client is loaded anywhere.
#[test]
#[ignore = "needs WIZ_DUMP_IMAGES"]
fn accepts_newer_build_with_same_code() {
    let mut image = Image::supported();
    image.set_timestamp(Image::SUPPORTED_BUILD + 1);
    for base in [0, 0x1_4000_0000, 0x7ff6_1234_0000] {
        image.rebase(base);
        let engine = Engine::resolve(&image).unwrap();
        assert_eq!(
            image.rva(engine.mesh.vtable.address().addr() as u64),
            Some(0x2ec_df78)
        );
    }
}

/// Changes one instruction in each place that we rely on, one place after the other.
#[test]
#[ignore = "needs WIZ_DUMP_IMAGES"]
fn rejects_newer_build_with_any_other_code() {
    const BREAKPOINT: u8 = 0xf4;
    let new_image = || {
        let mut image = Image::supported();
        image.rebase(0);
        image.set_timestamp(Image::SUPPORTED_BUILD + 1);
        image
    };
    let image = new_image();
    let engine = Engine::resolve(&image).unwrap();
    let lines = compatibility::engine_lines(&engine);
    let functions = lines.iter().flat_map(|line| functions_in(line, &image));
    let compared = struct_layouts::compared_places();
    let mut places: Vec<_> = functions.chain(compared).collect();
    places.sort_unstable();
    places.dedup();
    assert!(places.len() > 150, "{}", places.len());
    let share = places.len().div_ceil(6);
    thread::scope(|scope| {
        for places in places.chunks(share) {
            scope.spawn(move || {
                let mut image = new_image();
                for &rva in places {
                    let byte = image.replace_byte(rva, BREAKPOINT);
                    let error = Engine::resolve(&image).err();
                    let is_rejected = matches!(error, Some(ResolveError::UnknownBuild { .. }));
                    assert!(is_rejected, "changed code at {rva:#x} is accepted");
                    image.replace_byte(rva, byte);
                }
            });
        }
    });
}
