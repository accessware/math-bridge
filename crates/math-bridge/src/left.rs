//! Left superscripts and subscripts.
//!
//! A script to the left of what it belongs to has nothing before it. The
//! tree has it as a [`NodeKind::Scripts`] whose base is empty, standing
//! before the item it belongs to, as in the TeX `{}_{92}^{238}U`. That is
//! what is printed, and what every notation but MathML writes. Several in a
//! row, as in `{}^a{}_bx`, are not simultaneous: the last is the closest.

use crate::{
	modified::core_sign,
	symbols::{OperatorClass, operator_class},
	tree::{Node, NodeKind},
};

/// True for scripts with nothing that they are on.
pub(crate) fn is_left_script(node: &Node) -> bool {
	matches!(&node.kind, NodeKind::Scripts { base, .. } if base.is_empty_row())
}

/// True for something that scripts to its left can belong to: anything but
/// a sign that stands between other things, or ends one.
fn takes_left_scripts(node: &Node) -> bool {
	core_sign(node).is_none_or(|op| {
		matches!(
			operator_class(op),
			OperatorClass::Prefix
				| OperatorClass::Open
				| OperatorClass::OpenQuote
				| OperatorClass::Ellipsis
				| OperatorClass::Other
		)
	})
}

/// What each left script in `items` belongs to: the first item after it and
/// any others like it. `None` for one with nothing to belong to, and for
/// everything else. Nothing at all if there are no left scripts.
pub(crate) fn carriers(items: &[Node]) -> Vec<Option<usize>> {
	if !items.iter().any(is_left_script) {
		return Vec::new();
	}
	let mut found = vec![None; items.len()];
	let mut next = None;
	for (i, item) in items.iter().enumerate().rev() {
		if is_left_script(item) {
			found[i] = next;
		} else {
			next = takes_left_scripts(item).then_some(i);
		}
	}
	found
}
