//! Translation between math notations: Nemeth braille, UEB, LaTeX, AsciiMath,
//! MathML, and Office Math.
//!
//! Offsets are counted as Python counts the characters of a `str`.

use math_bridge_api::{self as api, OffsetUnit, Settings, Side};
use pyo3::{create_exception, exceptions::PyValueError, prelude::*, types::PyTuple};

create_exception!(
	mathbridge,
	MathBridgeError,
	PyValueError,
	"An unknown notation or side, or an offset outside the text. Bad math is never an error: it is \
	 reported in the problems of the result."
);

fn error(e: api::Error) -> PyErr {
	MathBridgeError::new_err(e.to_string())
}

/// Python counts characters.
const UNIT: OffsetUnit = OffsetUnit::Scalar;

/// One problem that was found in reading or writing.
#[pyclass(frozen, module = "mathbridge", get_all)]
struct Problem {
	/// "incomplete", "ambiguous", "unsupported", or "malformed".
	kind: &'static str,
	/// What exactly, such as "missing_denominator". Codes may be added.
	code: String,
	/// A sentence for people. The wording may change; match on code.
	message: String,
	/// Where it begins in the text that was read, or None.
	start: Option<usize>,
	/// Where it ends, or None.
	end: Option<usize>,
	/// For an ambiguous reading, the readings that were not chosen.
	alternatives: Vec<String>,
}

#[pymethods]
impl Problem {
	fn __repr__(&self) -> String {
		let at = match (self.start, self.end) {
			(Some(start), Some(end)) => format!(" at {start}..{end}"),
			_ => String::new(),
		};
		format!("<Problem {} {}{at}: {:?}>", self.kind, self.code, self.message)
	}
}

fn problems(found: Vec<api::Problem>) -> Vec<Problem> {
	found
		.into_iter()
		.map(|p| Problem {
			kind: p.class,
			code: p.code,
			message: p.message,
			start: p.start,
			end: p.end,
			alternatives: p.alternatives,
		})
		.collect()
}

/// A translation of one text, with the problems found and a map between
/// positions in the two texts.
#[pyclass(frozen, module = "mathbridge")]
struct Translation {
	inner: api::Translation,
}

#[pymethods]
impl Translation {
	/// The text that was written.
	#[getter]
	fn text(&self) -> &str {
		self.inner.text()
	}

	/// The text that was read.
	#[getter]
	fn source(&self) -> &str {
		self.inner.source()
	}

	/// What was found in reading the source, then what could not be written.
	/// All of the positions are in the source.
	#[getter]
	fn problems(&self) -> Vec<Problem> {
		problems(self.inner.problems())
	}

	/// True if nothing was found: the only case in which the translation can
	/// be taken at face value.
	#[getter]
	fn is_clean(&self) -> bool {
		self.inner.is_clean()
	}

	/// Where a position in the source is in the text that was written. With
	/// after=True, a position between two things goes with the one after it.
	#[pyo3(signature = (offset, after = false))]
	fn to_target(&self, offset: usize, after: bool) -> PyResult<usize> {
		self.inner.to_target(offset, after).map_err(error)
	}

	/// Where a position in the text that was written is in the source.
	#[pyo3(signature = (offset, after = false))]
	fn to_source(&self, offset: usize, after: bool) -> PyResult<usize> {
		self.inner.to_source(offset, after).map_err(error)
	}

	fn __str__(&self) -> &str {
		self.inner.text()
	}

	fn __repr__(&self) -> String {
		format!("<Translation {:?}, {} problems>", self.inner.text(), self.inner.problems().len())
	}
}

/// Translates text from one notation to another.
///
/// The notations are named as in NOTATIONS. Braille that is read may be
/// Unicode braille or Braille ASCII; ascii_braille=True writes Braille ASCII.
/// close_unfinished says whether to write the closing signs of what the input
/// left open (None leaves it to each notation). ueb_grade1=True says that grade
/// 1 mode is in effect around the UEB already. omit_namespaces=True leaves the
/// namespace declaration off MathML and Office Math.
#[pyfunction]
#[pyo3(signature = (text, from_notation, to_notation, *, ascii_braille = false, close_unfinished = None, ueb_grade1 = false, omit_namespaces = false))]
fn translate(
	text: &str,
	from_notation: &str,
	to_notation: &str,
	ascii_braille: bool,
	close_unfinished: Option<bool>,
	ueb_grade1: bool,
	omit_namespaces: bool,
) -> PyResult<Translation> {
	let settings = Settings { ascii_braille, close_unfinished, ueb_grade1, omit_namespaces };
	let inner = api::translate(text, from_notation, to_notation, &settings, UNIT).map_err(error)?;
	Ok(Translation { inner })
}

/// Two texts of one expression, such as its braille and its LaTeX, kept in
/// step: an edit to either is carried to the other, and changes the other
/// only where it makes a difference.
///
/// A side is named "first" or "second", or by its notation when the two
/// notations differ: editor.set_text("latex", r"\frac{1}{2}").
#[pyclass(module = "mathbridge")]
struct Editor {
	inner: api::Editor,
}

impl Editor {
	fn side(&self, name: &str) -> PyResult<Side> {
		match name {
			"first" => return Ok(Side::First),
			"second" => return Ok(Side::Second),
			_ => {}
		}
		let matching: Vec<Side> = [Side::First, Side::Second]
			.into_iter()
			.filter(|&s| self.inner.notation(s).eq_ignore_ascii_case(name))
			.collect();
		match matching[..] {
			[side] => Ok(side),
			[] => Err(MathBridgeError::new_err(format!(
				"no side is called {name:?}; the sides are \"first\" ({}) and \"second\" ({})",
				self.inner.notation(Side::First),
				self.inner.notation(Side::Second)
			))),
			_ => Err(MathBridgeError::new_err(format!("both sides are {name}; name them \"first\" and \"second\""))),
		}
	}
}

#[pymethods]
impl Editor {
	/// Two empty texts, in these notations. The settings are those of
	/// translate().
	#[new]
	#[pyo3(signature = (first, second, *, ascii_braille = false, close_unfinished = None, ueb_grade1 = false, omit_namespaces = false))]
	fn new(
		first: &str,
		second: &str,
		ascii_braille: bool,
		close_unfinished: Option<bool>,
		ueb_grade1: bool,
		omit_namespaces: bool,
	) -> PyResult<Editor> {
		let settings = Settings { ascii_braille, close_unfinished, ueb_grade1, omit_namespaces };
		Ok(Editor { inner: api::Editor::new(first, second, &settings, UNIT).map_err(error)? })
	}

	/// The notations of the two sides.
	#[getter]
	fn notations<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
		PyTuple::new(py, [self.inner.notation(Side::First), self.inner.notation(Side::Second)])
	}

	/// The text of a side.
	fn text(&self, side: &str) -> PyResult<String> {
		Ok(self.inner.text(self.side(side)?).to_string())
	}

	/// Replaces the text of a side, and carries the difference to the other.
	/// Returns what happened to the other: "none", "merged" (changed only
	/// where the edit made a difference), or "rewritten" (translated again).
	fn set_text(&mut self, side: &str, text: &str) -> PyResult<&'static str> {
		let side = self.side(side)?;
		Ok(self.inner.set_text(side, text).name())
	}

	/// Replaces text[start:end] of a side, and carries that to the other.
	/// Returns what happened to the other, as set_text() does. On error
	/// nothing changes.
	fn replace(&mut self, side: &str, start: usize, end: usize, text: &str) -> PyResult<&'static str> {
		let side = self.side(side)?;
		Ok(self.inner.replace(side, start, end, text).map_err(error)?.name())
	}

	/// Sets both texts as they were saved. The second is kept if it still
	/// says the same as the first, and translated again if not.
	fn restore(&mut self, first: &str, second: &str) -> &'static str {
		self.inner.restore(first, second).name()
	}

	/// What was found in reading the text of a side, and then what could not
	/// be carried to the other. The positions are in the text of that side.
	fn problems(&self, side: &str) -> PyResult<Vec<Problem>> {
		Ok(problems(self.inner.problems(self.side(side)?)))
	}

	/// Where a cursor at offset in the text of a side belongs in the other,
	/// so that typing there does what typing here would.
	fn locate(&self, side: &str, offset: usize) -> PyResult<usize> {
		self.inner.locate(self.side(side)?, offset).map_err(error)
	}

	/// The text of a side in another notation, such as "mathml" for a screen
	/// reader to speak.
	fn render(&self, side: &str, notation: &str) -> PyResult<String> {
		self.inner.render(self.side(side)?, notation).map_err(error)
	}

	fn __repr__(&self) -> String {
		format!(
			"<Editor {} {:?}, {} {:?}>",
			self.inner.notation(Side::First),
			self.inner.text(Side::First),
			self.inner.notation(Side::Second),
			self.inner.text(Side::Second)
		)
	}
}

/// Translation between math notations: Nemeth braille, UEB, LaTeX, AsciiMath,
/// MathML, and Office Math, that keeps working on unfinished input.
#[pymodule]
fn mathbridge(m: &Bound<'_, PyModule>) -> PyResult<()> {
	m.add_function(wrap_pyfunction!(translate, m)?)?;
	m.add_class::<Translation>()?;
	m.add_class::<Problem>()?;
	m.add_class::<Editor>()?;
	m.add("MathBridgeError", m.py().get_type::<MathBridgeError>())?;
	m.add("NOTATIONS", PyTuple::new(m.py(), api::notation_names())?)?;
	Ok(())
}
