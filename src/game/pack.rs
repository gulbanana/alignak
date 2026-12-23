//! Unreal's IoStore containers, which hold the game's files. A container is a `.utoc`, listing
//! what is in it, and a `.ucas` with the contents, in blocks of 64 KiB compressed with Oodle.
//!
//! Epic doesn't document the format. This follows what version 1.2 of the game contains, and
//! covers no more than that: no encryption, and no containers split over several files.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use oozextract::Extractor;

const MAGIC: &[u8] = b"-==--==--==--==-";
const HEADER: usize = 144;
/// Those between which nothing we read has moved.
const VERSIONS: std::ops::RangeInclusive<u8> = 5..=8;

const ENCRYPTED: u8 = 2;
const SIGNED: u8 = 4;
const INDEXED: u8 = 8;

/// Marks the end of a list in the index.
const NONE: u32 = u32::MAX;

/// Every container in a folder.
pub struct Packs(Vec<Pack>);

struct Pack {
    data: File,
    /// The place of each file in `chunks`, by its path in lower case.
    files: HashMap<String, usize>,
    /// Where each file starts and how long it is, as if nothing were compressed.
    chunks: Vec<(u64, u64)>,
    blocks: Vec<Block>,
    block_size: u64,
}

#[derive(Clone, Copy)]
struct Block {
    offset: u64,
    compressed: usize,
    size: usize,
    is_compressed: bool,
}

impl Packs {
    /// Errors complete the sentence "There are no icons, because".
    pub fn open(folder: &Path) -> Result<Self, String> {
        let entries = fs::read_dir(folder).map_err(|_| "the game's data files aren't there")?;
        let mut packs = Vec::new();
        for entry in entries {
            let path = entry.map_err(|error| error.to_string())?.path();
            // `global` holds only what the engine needs to start.
            if path
                .extension()
                .is_some_and(|extension| extension == "utoc")
                && path.file_stem().is_some_and(|name| name != "global")
            {
                let name = path.file_name().unwrap_or_default().display();
                packs.push(Pack::open(&path).map_err(|error| format!("{name} {error}"))?);
            }
        }
        if packs.is_empty() {
            return Err("the game's data files aren't there".into());
        }
        Ok(Self(packs))
    }

    /// A whole file, such as `FactoryGame/Content/X.uasset`, or `None` if there is none.
    pub fn read(&self, path: &str) -> Result<Option<Vec<u8>>, String> {
        let path = path.to_lowercase();
        let found = |pack: &&Pack| pack.files.contains_key(&path);
        match self.0.iter().find(found) {
            Some(pack) => pack.read(pack.files[&path]).map(Some),
            None => Ok(None),
        }
    }
}

impl Pack {
    fn open(path: &Path) -> Result<Self, String> {
        let bytes = fs::read(path).map_err(|error| format!("couldn't be read: {error}"))?;
        let data = File::open(path.with_extension("ucas"))
            .map_err(|error| format!("has no contents: {error}"))?;
        Self::parse(&bytes, data)
    }

    fn parse(bytes: &[u8], data: File) -> Result<Self, String> {
        let mut toc = Reader(bytes);
        if !bytes.starts_with(MAGIC) {
            return Err("isn't readable: its contents aren't a container".into());
        }
        let mut header = Reader(toc.take(HEADER)?);
        header.take(MAGIC.len())?;
        let version = header.u32()? as u8;
        if !VERSIONS.contains(&version) {
            return Err(format!(
                "is in version {version} of its format, which is unknown"
            ));
        }
        let header_size = header.count()?;
        let entries = header.count()?;
        let block_count = header.count()?;
        let block_entry_size = header.count()?;
        let method_count = header.count()?;
        let method_length = header.count()?;
        let block_size = u64::from(header.u32()?);
        let index_size = header.count()?;
        let partitions = header.u32()?;
        header.take(8 + 16)?; // The container's ID and its encryption key's.
        let flags = header.u32()? as u8;
        let seeds = header.count()?;
        header.take(8)?; // The size of a partition.
        let unhashed = header.count()?;
        if flags & ENCRYPTED != 0 {
            return Err("is encrypted".into());
        }
        if flags & INDEXED == 0 {
            return Err("doesn't name its files".into());
        }
        if header_size != HEADER || block_entry_size != 12 || partitions != 1 || block_size == 0 {
            return Err("is laid out in an unknown way".into());
        }

        toc.table(entries, 12)?; // The files' IDs.
        let chunks = toc
            .table(entries, 10)?
            .as_chunks::<10>()
            .0
            .iter()
            // Unlike everything else, big end first.
            .map(|entry| {
                let number = |bytes: &[u8]| bytes.iter().fold(0, |n, &b| n << 8 | u64::from(b));
                (number(&entry[..5]), number(&entry[5..]))
            })
            .collect();
        toc.table(seeds, 4)?;
        toc.table(unhashed, 4)?;
        let blocks = toc.table(block_count, block_entry_size)?;
        let methods = toc.table(method_count, method_length)?;
        if methods
            .chunks_exact(method_length.max(1))
            .any(|name| !name.starts_with(b"Oodle\0"))
        {
            return Err("is compressed in an unknown way".into());
        }
        let blocks = blocks
            .as_chunks::<12>()
            .0
            .iter()
            .map(|entry| {
                let number =
                    |bytes: &[u8]| bytes.iter().rev().fold(0, |n, &b| n << 8 | u64::from(b));
                Block {
                    offset: number(&entry[..5]),
                    compressed: number(&entry[5..8]) as usize,
                    size: number(&entry[8..11]) as usize,
                    is_compressed: entry[11] != 0,
                }
            })
            .collect();
        if flags & SIGNED != 0 {
            let length = toc.count()?;
            toc.table(length, 2)?;
            toc.table(block_count, 20)?;
        }
        let files = index(toc.take(index_size)?)?;
        Ok(Self {
            data,
            files,
            chunks,
            blocks,
            block_size,
        })
    }

    fn read(&self, file: usize) -> Result<Vec<u8>, String> {
        let &(offset, length) = self.chunks.get(file).ok_or("it isn't where it should be")?;
        let first = (offset / self.block_size) as usize;
        let skipped = (offset % self.block_size) as usize;
        let end = skipped + length as usize;
        let mut content = Vec::new();
        for block in self.blocks.iter().skip(first) {
            if content.len() >= end {
                break;
            }
            self.read_block(*block, &mut content)?;
        }
        if content.len() < end {
            return Err("it is cut short".into());
        }
        content.truncate(end);
        content.drain(..skipped);
        Ok(content)
    }

    fn read_block(&self, block: Block, content: &mut Vec<u8>) -> Result<(), String> {
        let mut stored = vec![0; block.compressed];
        let mut data = &self.data;
        data.seek(SeekFrom::Start(block.offset))
            .and_then(|_| data.read_exact(&mut stored))
            .map_err(|error| error.to_string())?;
        if block.is_compressed {
            let start = content.len();
            content.resize(start + block.size, 0);
            let size = Extractor::new()
                .read_from_slice(&stored, &mut content[start..])
                .map_err(|error| format!("it couldn't be decompressed: {error}"))?;
            if size != block.size {
                return Err("it decompressed to the wrong size".into());
            }
        } else {
            // It may be padded.
            content.extend(stored.get(..block.size).ok_or("a block is cut short")?);
        }
        Ok(())
    }
}

/// Reads the tree of folders into full paths.
fn index(bytes: &[u8]) -> Result<HashMap<String, usize>, String> {
    let mut reader = Reader(bytes);
    let mount = reader.string()?;
    let mount = mount.trim_start_matches("../").to_lowercase();
    // Name, first folder inside, next folder beside, first file inside.
    let folders: Vec<[u32; 4]> = reader.records()?;
    // Name, next file beside, place in the list of chunks.
    let files: Vec<[u32; 3]> = reader.records()?;
    let count = reader.count()?;
    let names = (0..count)
        .map(|_| Ok(reader.string()?.to_lowercase()))
        .collect::<Result<Vec<_>, String>>()?;

    let broken = || "has a broken index".to_owned();
    let name = |index: u32| names.get(index as usize).ok_or_else(broken);
    let mut paths = HashMap::new();
    let mut waiting = vec![(0, mount)];
    // Each is reached once, unless the lists go in circles.
    let (mut folders_left, mut files_left) = (folders.len(), files.len());
    while let Some((folder, parent)) = waiting.pop() {
        folders_left = folders_left.checked_sub(1).ok_or_else(broken)?;
        let &[title, inside, beside, mut file] = folders.get(folder as usize).ok_or_else(broken)?;
        let path = match title {
            NONE => parent.clone(),
            title => format!("{parent}{}/", name(title)?),
        };
        while file != NONE {
            files_left = files_left.checked_sub(1).ok_or_else(broken)?;
            let &[title, next, chunk] = files.get(file as usize).ok_or_else(broken)?;
            paths.insert(format!("{path}{}", name(title)?), chunk as usize);
            file = next;
        }
        if beside != NONE {
            waiting.push((beside, parent));
        }
        if inside != NONE {
            waiting.push((inside, path));
        }
    }
    Ok(paths)
}

/// Takes values off the front, small end first.
struct Reader<'b>(&'b [u8]);

impl<'b> Reader<'b> {
    fn take(&mut self, length: usize) -> Result<&'b [u8], String> {
        let (taken, rest) = self.0.split_at_checked(length).ok_or("is cut short")?;
        self.0 = rest;
        Ok(taken)
    }

    fn table(&mut self, count: usize, size: usize) -> Result<&'b [u8], String> {
        self.take(count.checked_mul(size).ok_or("is cut short")?)
    }

    fn u32(&mut self) -> Result<u32, String> {
        let bytes = self.take(4)?;
        Ok(u32::from_le_bytes(bytes.try_into().expect("four bytes")))
    }

    fn count(&mut self) -> Result<usize, String> {
        Ok(self.u32()? as usize)
    }

    /// A counted list of records of `N` numbers.
    fn records<const N: usize>(&mut self) -> Result<Vec<[u32; N]>, String> {
        let count = self.count()?;
        let mut table = Reader(self.table(count, 4 * N)?);
        (0..count)
            .map(|_| {
                let mut record = [0; N];
                for number in &mut record {
                    *number = table.u32()?;
                }
                Ok(record)
            })
            .collect()
    }

    /// Text ends with a zero. A negative length means UTF-16.
    fn string(&mut self) -> Result<String, String> {
        let length = self.u32()? as i32;
        let units = length.unsigned_abs() as usize;
        let text = if length < 0 {
            let (pairs, _) = self.table(units, 2)?.as_chunks();
            let units: Vec<_> = pairs.iter().map(|&pair| u16::from_le_bytes(pair)).collect();
            String::from_utf16_lossy(&units)
        } else {
            String::from_utf8_lossy(self.take(units)?).into_owned()
        };
        Ok(text.trim_end_matches('\0').to_owned())
    }
}
