#![doc = include_str!("../README.md")]
#![no_std]
#![allow(non_camel_case_types)]
#![allow(non_snake_case)]
#![allow(non_upper_case_globals)]
#![allow(clippy::all)]

// The C runtime shims allocate memory.
#[cfg(any(all(target_arch = "wasm32", target_os = "unknown"), target_os = "none"))]
extern crate alloc;

// The virtual file registry of wasm32-unknown-unknown uses std collections and locks.
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
extern crate std;

pub mod sys {
	#![allow(non_camel_case_types)]
	#![allow(non_snake_case)]
	#![allow(non_upper_case_globals)]
	#![allow(clippy::all)]

	include!(concat!(env!("OUT_DIR"), "/bindings.rs"));
}

include!(concat!(env!("OUT_DIR"), "/root_reexports.rs"));
include!(concat!(env!("OUT_DIR"), "/convenience.rs"));

/// Upstream NOVAS C version used by this crate.
pub const NOVAS_UPSTREAM_VERSION: &str = env!("NOVAS_UPSTREAM_VERSION");

/// Absolute path to the bundled upstream NOVAS source directory used for this build.
pub const NOVAS_SOURCE_PATH: &str = env!("NOVAS_SOURCE_PATH");

/// Deprecated compatibility alias for `NOVAS_SOURCE_PATH`.
#[deprecated(note = "Use NOVAS_SOURCE_PATH")]
pub const NOVAS_ARCHIVE_PATH: &str = NOVAS_SOURCE_PATH;

/// Registers a virtual file for the wasm32-unknown-unknown runtime.
///
/// When NOVAS C code calls `fopen` on this target, lookups are resolved from
/// the registered virtual file table. On non-wasm targets this function is a
/// no-op because NOVAS uses the host file system directly.
///
/// On bare-metal targets (`target_os = "none"`) this function is a no-op too.
/// The only file available there is `cio_ra.bin`, when the `embedded-cio-ra`
/// feature is enabled.
pub fn register_virtual_file(name: &str, bytes: &[u8]) {
	#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
	c_runtime_shims::register_virtual_file(name, bytes);

	#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
	let _ = (name, bytes);
}

/// C library functions that NOVAS calls, for targets without a C library:
/// wasm32-unknown-unknown and bare-metal targets (`target_os = "none"`).
///
/// Inside this module, `target_os = "unknown"` identifies wasm32-unknown-unknown.
#[cfg(any(all(target_arch = "wasm32", target_os = "unknown"), target_os = "none"))]
mod c_runtime_shims {
	use alloc::alloc::{alloc_zeroed, dealloc, Layout};
	use alloc::boxed::Box;
	use alloc::string::String;
	use core::ffi::{c_char, c_int, c_long, c_void, CStr};
	use core::ptr;
	#[cfg(target_os = "unknown")]
	use std::{
		borrow::Cow,
		collections::HashMap,
		sync::{Mutex, OnceLock},
		vec::Vec,
	};

	/// Gives the symbol name of a C function.
	///
	/// On wasm32-unknown-unknown the C code is compiled against the Emscripten
	/// headers, thus the functions keep their standard names.
	#[cfg(target_os = "unknown")]
	macro_rules! c_symbol {
		($name:literal) => {
			$name
		};
	}

	/// Gives the symbol name of a C function.
	///
	/// On bare-metal targets the headers in `freestanding/` add the `novas_`
	/// prefix. The prefix prevents a collision with the C library of a firmware.
	#[cfg(target_os = "none")]
	macro_rules! c_symbol {
		($name:literal) => {
			concat!("novas_", $name)
		};
	}

	/// Content of a virtual file.
	#[cfg(target_os = "unknown")]
	type FileData = Vec<u8>;

	/// Content of a virtual file.
	#[cfg(target_os = "none")]
	type FileData = &'static [u8];

	struct VirtualFile {
		data: FileData,
		position: usize,
	}

	/// Alignment of the memory that `malloc` returns. It is sufficient for all C types.
	const MALLOC_ALIGNMENT: usize = 16;

	/// Size of the header that `malloc` puts before the memory that it returns.
	/// The header contains the size of the allocation, which `free` needs.
	const MALLOC_HEADER_SIZE: usize = MALLOC_ALIGNMENT;

	#[cfg(target_os = "unknown")]
	fn virtual_files() -> &'static Mutex<HashMap<String, Vec<u8>>> {
		static FILES: OnceLock<Mutex<HashMap<String, Vec<u8>>>> = OnceLock::new();
		FILES.get_or_init(|| {
			let files = {
				#[cfg(feature = "embedded-cio-ra")]
				{
					let mut files = HashMap::new();
					let cio_bin = include_bytes!(env!("NOVAS_CIO_RA_BIN_PATH")).to_vec();
					files.insert(String::from("cio_ra.bin"), cio_bin.clone());
					files.insert(String::from("./cio_ra.bin"), cio_bin);
					files
				}

				#[cfg(not(feature = "embedded-cio-ra"))]
				{
					HashMap::new()
				}
			};
			Mutex::new(files)
		})
	}

	#[cfg(target_os = "unknown")]
	pub(super) fn register_virtual_file(name: &str, bytes: &[u8]) {
		let key = normalize_path(name).into_owned();
		virtual_files()
			.lock()
			.expect("virtual file registry poisoned")
			.insert(key, bytes.to_vec());
	}

	#[cfg(target_os = "unknown")]
	fn normalize_path(path: &str) -> Cow<'_, str> {
		if path.contains('\\') {
			Cow::Owned(path.replace('\\', "/"))
		} else {
			Cow::Borrowed(path)
		}
	}

	#[cfg(target_os = "unknown")]
	fn lookup_virtual_file(path: &str) -> Option<FileData> {
		let normalized = normalize_path(path);
		let filename = normalized.rsplit('/').next().unwrap_or(normalized.as_ref());

		let files = virtual_files()
			.lock()
			.expect("virtual file registry poisoned");

		files
			.get(normalized.as_ref())
			.or_else(|| files.get(filename))
			.cloned()
	}

	/// Finds a virtual file on a bare-metal target.
	///
	/// `core` has no lock, thus there is no registry. The only virtual file is
	/// the embedded `cio_ra.bin`.
	#[cfg(target_os = "none")]
	fn lookup_virtual_file(path: &str) -> Option<FileData> {
		#[cfg(feature = "embedded-cio-ra")]
		if path.rsplit(['/', '\\']).next() == Some("cio_ra.bin") {
			return Some(include_bytes!(env!("NOVAS_CIO_RA_BIN_PATH")));
		}

		let _ = path;
		None
	}

	fn c_string(ptr: *const c_char) -> Option<String> {
		if ptr.is_null() {
			return None;
		}

		// SAFETY: The NOVAS C calls are expected to pass valid null-terminated strings.
		let string = unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned();
		Some(string)
	}

	#[export_name = c_symbol!("malloc")]
	pub extern "C" fn malloc(size: usize) -> *mut c_void {
		if size == 0 {
			return ptr::null_mut();
		}

		let Some(layout) = size
			.checked_add(MALLOC_HEADER_SIZE)
			.and_then(|total| Layout::from_size_align(total, MALLOC_ALIGNMENT).ok())
		else {
			return ptr::null_mut();
		};

		// SAFETY: the size of `layout` is not zero.
		let header = unsafe { alloc_zeroed(layout) };
		if header.is_null() {
			return ptr::null_mut();
		}

		// SAFETY: the allocation is aligned for `usize` and is larger than the header.
		unsafe {
			header.cast::<usize>().write(layout.size());
			header.add(MALLOC_HEADER_SIZE).cast()
		}
	}

	#[export_name = c_symbol!("calloc")]
	pub extern "C" fn calloc(nmemb: usize, size: usize) -> *mut c_void {
		let Some(total) = nmemb.checked_mul(size) else {
			return ptr::null_mut();
		};
		malloc(total)
	}

	#[export_name = c_symbol!("free")]
	pub extern "C" fn free(ptr: *mut c_void) {
		if ptr.is_null() {
			return;
		}

		// SAFETY: `ptr` was returned by `malloc`, thus the header is before it
		// and contains the size that was used for the allocation.
		unsafe {
			let header = ptr.cast::<u8>().sub(MALLOC_HEADER_SIZE);
			let size = header.cast::<usize>().read();
			dealloc(header, Layout::from_size_align_unchecked(size, MALLOC_ALIGNMENT));
		}
	}

	#[export_name = c_symbol!("strcpy")]
	pub extern "C" fn strcpy(destination: *mut c_char, source: *const c_char) -> *mut c_char {
		if destination.is_null() || source.is_null() {
			return destination;
		}

		let mut i = 0usize;
		loop {
			// SAFETY: caller must provide valid pointers as required by C strcpy.
			let byte = unsafe { *source.add(i) };
			// SAFETY: caller must provide enough writable space in destination.
			unsafe { *destination.add(i) = byte };
			if byte == 0 {
				break;
			}
			i += 1;
		}

		destination
	}

	#[export_name = c_symbol!("toupper")]
	pub extern "C" fn toupper(character: c_int) -> c_int {
		if (b'a' as c_int..=b'z' as c_int).contains(&character) {
			character - ((b'a' - b'A') as c_int)
		} else {
			character
		}
	}

	#[export_name = c_symbol!("fopen")]
	pub extern "C" fn fopen(path: *const c_char, mode: *const c_char) -> *mut c_void {
		let Some(path) = c_string(path) else {
			return ptr::null_mut();
		};
		let Some(mode) = c_string(mode) else {
			return ptr::null_mut();
		};

		if !mode.contains('r') {
			return ptr::null_mut();
		}

		let Some(data) = lookup_virtual_file(&path) else {
			return ptr::null_mut();
		};

		let file = Box::new(VirtualFile { data, position: 0 });
		Box::into_raw(file) as *mut c_void
	}

	#[export_name = c_symbol!("fclose")]
	pub extern "C" fn fclose(stream: *mut c_void) -> c_int {
		if stream.is_null() {
			return -1;
		}

		// SAFETY: `stream` was produced by `Box::into_raw` in `fopen`.
		unsafe {
			drop(Box::from_raw(stream as *mut VirtualFile));
		}

		0
	}

	#[export_name = c_symbol!("fread")]
	pub extern "C" fn fread(
		ptr: *mut c_void,
		size: usize,
		nmemb: usize,
		stream: *mut c_void,
	) -> usize {
		if ptr.is_null() || stream.is_null() || size == 0 || nmemb == 0 {
			return 0;
		}

		let Some(total_bytes) = size.checked_mul(nmemb) else {
			return 0;
		};

		// SAFETY: `stream` is expected to be a valid pointer returned by `fopen`.
		let file = unsafe { &mut *(stream as *mut VirtualFile) };

		let available = file.data.len().saturating_sub(file.position);
		let to_read = total_bytes.min(available);

		if to_read == 0 {
			return 0;
		}

		// SAFETY: destination pointer is provided by C caller and `to_read` bytes
		// are copied from in-bounds source slice.
		unsafe {
			ptr::copy_nonoverlapping(file.data.as_ptr().add(file.position), ptr as *mut u8, to_read);
		}

		file.position += to_read;
		to_read / size
	}

	#[export_name = c_symbol!("fseek")]
	pub extern "C" fn fseek(stream: *mut c_void, offset: c_long, whence: c_int) -> c_int {
		if stream.is_null() {
			return -1;
		}

		const SEEK_SET: c_int = 0;
		const SEEK_CUR: c_int = 1;
		const SEEK_END: c_int = 2;

		// SAFETY: `stream` is expected to be a valid pointer returned by `fopen`.
		let file = unsafe { &mut *(stream as *mut VirtualFile) };

		let base = match whence {
			SEEK_SET => 0_i128,
			SEEK_CUR => file.position as i128,
			SEEK_END => file.data.len() as i128,
			_ => return -1,
		};

		let target = base + offset as i128;
		if target < 0 || target as usize > file.data.len() {
			return -1;
		}

		file.position = target as usize;
		0
	}
}
