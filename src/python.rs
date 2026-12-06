//! CPython bindings (feature `python`); the public Python package is `ctok_rs`.
use crate::{counter, Error, Family};
use pyo3::exceptions::{PyNotImplementedError, PyRuntimeError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyAnyMethods, PyBool, PyInt, PyString};
use std::borrow::Cow;

/// A `version` argument: a `str`, with its Python `repr` kept for error messages.
struct Version {
    value: String,
    repr: String,
}

impl Version {
    fn default_arg() -> Version {
        Version {
            value: "3.0".to_string(),
            repr: "'3.0'".to_string(),
        }
    }

    fn family(&self) -> PyResult<Family> {
        Family::from_version(&self.value).map_err(|e| self.error(e))
    }

    fn error(&self, err: Error) -> PyErr {
        match err {
            Error::UnknownVersion(_) => {
                PyNotImplementedError::new_err(format!("Unknown Claude tokenizer version: {}", self.repr))
            }
            Error::Vocabulary(msg) => PyRuntimeError::new_err(format!("vocabulary error: {msg}")),
        }
    }
}

impl<'a, 'py> FromPyObject<'a, 'py> for Version {
    type Error = PyErr;

    fn extract(ob: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        let repr = ob.repr()?.to_string();
        if !ob.is_instance_of::<PyString>() {
            return Err(PyTypeError::new_err(format!(
                "version must be a string like \"4.7\", not {repr}"
            )));
        }
        Ok(Version {
            value: ob.extract()?,
            repr,
        })
    }
}

/// Decodes `surrogatepass` UTF-8 bytes, turning every lone surrogate into U+FFFD.
fn decode_surrogatepass(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    let mut rest = bytes;
    while !rest.is_empty() {
        match std::str::from_utf8(rest) {
            Ok(s) => {
                out.push_str(s);
                break;
            }
            Err(e) => {
                let valid = e.valid_up_to();
                out.push_str(std::str::from_utf8(&rest[..valid]).unwrap());
                out.push('\u{FFFD}');
                let skip = if rest[valid] == 0xED && rest.len() >= valid + 3 {
                    3
                } else {
                    1
                };
                rest = &rest[valid + skip..];
            }
        }
    }
    out
}

fn text_arg<'a>(text: &'a Bound<'_, PyAny>) -> PyResult<Cow<'a, str>> {
    let Ok(s) = text.cast::<PyString>() else {
        let name = text.get_type().name()?;
        return Err(PyTypeError::new_err(format!("text must be str, not {name}")));
    };
    match s.to_str() {
        Ok(v) => Ok(Cow::Borrowed(v)),
        Err(_) => {
            let encoded = text.call_method1("encode", ("utf-8", "surrogatepass"))?;
            let bytes: Vec<u8> = encoded.extract()?;
            Ok(Cow::Owned(decode_surrogatepass(&bytes)))
        }
    }
}

/// A `threads` argument: an `int` of at least 0 (a `bool` would silently mean 0 or 1, so it is refused).
struct Threads(usize);

impl<'a, 'py> FromPyObject<'a, 'py> for Threads {
    type Error = PyErr;

    fn extract(ob: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        if ob.is_instance_of::<PyBool>() || !ob.is_instance_of::<PyInt>() {
            let name = ob.get_type().name()?;
            return Err(PyTypeError::new_err(format!("threads must be an int, not {name}")));
        }
        let n: i128 = ob.extract()?;
        usize::try_from(n)
            .map(Threads)
            .map_err(|_| PyValueError::new_err("threads must be >= 0 (0 = all cores)"))
    }
}

/// Reconstructed token count of `text` as a single user message.
#[pyfunction]
#[pyo3(signature = (text, version = Version::default_arg()), text_signature = "(text, version='3.0')")]
fn token_count(py: Python<'_>, text: &Bound<'_, PyAny>, version: Version) -> PyResult<usize> {
    let family = version.family()?;
    let text = text_arg(text)?;
    py.detach(|| counter(family).map(|c| c.count(&text)))
        .map_err(|e| version.error(e))
}

/// Token counts of every text of an iterable of `str`, in order, on up to `threads` threads.
#[pyfunction]
#[pyo3(
    signature = (texts, version = Version::default_arg(), threads = Threads(1)),
    text_signature = "(texts, version='3.0', threads=1)"
)]
fn token_counts(py: Python<'_>, texts: &Bound<'_, PyAny>, version: Version, threads: Threads) -> PyResult<Vec<usize>> {
    let threads = threads.0;
    let family = version.family()?;
    let items: Vec<Bound<'_, PyAny>> = texts.try_iter()?.collect::<PyResult<_>>()?;
    let mut owned: Vec<String> = Vec::with_capacity(items.len());
    for item in &items {
        owned.push(text_arg(item)?.into_owned());
    }
    py.detach(|| counter(family).map(|c| c.count_batch_threads(&owned, threads)))
        .map_err(|e| version.error(e))
}

/// Heap bytes held by the loaded vocabulary of `version` (trie, character sets, caches).
#[pyfunction]
#[pyo3(signature = (version = Version::default_arg()), text_signature = "(version='3.0')")]
fn memory_bytes(py: Python<'_>, version: Version) -> PyResult<usize> {
    let family = version.family()?;
    py.detach(|| counter(family).map(|c| c.memory_bytes()))
        .map_err(|e| version.error(e))
}

/// The model's irreversible text normalization (NFC plus the family's quote folding).
#[pyfunction]
#[pyo3(signature = (text, version = Version::default_arg()), text_signature = "(text, version='3.0')")]
fn normalize(py: Python<'_>, text: &Bound<'_, PyAny>, version: Version) -> PyResult<String> {
    let family = version.family()?;
    let text = text_arg(text)?;
    py.detach(|| counter(family).map(|c| c.normalize(&text)))
        .map_err(|e| version.error(e))
}

/// The marked stream the tiler tiles, in the public notation.
#[pyfunction]
#[pyo3(signature = (text, version = Version::default_arg()), text_signature = "(text, version='3.0')")]
fn marked_stream(py: Python<'_>, text: &Bound<'_, PyAny>, version: Version) -> PyResult<String> {
    let family = version.family()?;
    let text = text_arg(text)?;
    py.detach(|| counter(family).map(|c| c.marked_stream(&text)))
        .map_err(|e| version.error(e))
}

#[pymodule(gil_used = false)]
fn _ctok_rs(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(token_count, m)?)?;
    m.add_function(wrap_pyfunction!(token_counts, m)?)?;
    m.add_function(wrap_pyfunction!(memory_bytes, m)?)?;
    m.add_function(wrap_pyfunction!(normalize, m)?)?;
    m.add_function(wrap_pyfunction!(marked_stream, m)?)?;
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add("UPSTREAM_CTOK_VERSION", crate::UPSTREAM_CTOK_VERSION)?;
    m.add("UNICODE_PROVENANCE", crate::unicode_provenance())?;
    Ok(())
}
