use rustc_feature::AttributeStability;

use super::prelude::*;

const COLOR_LIST_TEMPLATE: AttributeTemplate = template!(List: &["color1, color2"]);

fn parse_color_list(
    cx: &mut AcceptContext<'_, '_>,
    args: &ArgParser,
) -> impl Iterator<Item = (Ident, Span)> {
    cx.expect_list(args, cx.attr_span)
        .map(|list| {
            list.mixed()
                .filter_map(|item| Some((item.meta_item_no_args()?.path().word()?, cx.attr_span)))
        })
        .into_iter()
        .flatten()
}

#[derive(Default)]
pub(crate) struct RustcColorRejectParser;
impl CombineAttributeParser for RustcColorRejectParser {
    const PATH: &[Symbol] = &[sym::rustc_color_reject];

    type Item = (Ident, Span);

    const CONVERT: ConvertFn<Self::Item> = |items, _| AttributeKind::RustcColorReject(items);

    const STABILITY: AttributeStability = unstable!(rustc_attrs);

    const ALLOWED_TARGETS: AllowedTargets<'_> =
        AllowedTargets::AllowList(&[Allow(Target::Fn), Allow(Target::ForeignFn)]);

    const TEMPLATE: AttributeTemplate = COLOR_LIST_TEMPLATE;

    fn extend(
        cx: &mut AcceptContext<'_, '_>,
        args: &ArgParser,
    ) -> impl IntoIterator<Item = Self::Item> {
        parse_color_list(cx, args)
    }
}

pub(crate) struct RustcColorEraseParser;
impl CombineAttributeParser for RustcColorEraseParser {
    const PATH: &[Symbol] = &[sym::rustc_color_erase];

    type Item = (Ident, Span);

    const CONVERT: ConvertFn<Self::Item> = |items, _| AttributeKind::RustcColorErase(items);

    const STABILITY: AttributeStability = unstable!(rustc_attrs);

    const SAFETY: super::AttributeSafety = super::AttributeSafety::Unsafe {
        note: "`rustc_color_erase` adds a safety obligation that the color is not present in the called function",
        unsafe_since: None,
    };

    const ALLOWED_TARGETS: AllowedTargets<'_> =
        AllowedTargets::AllowList(&[Allow(Target::Fn), Allow(Target::ForeignFn)]);

    const TEMPLATE: AttributeTemplate = COLOR_LIST_TEMPLATE;

    fn extend(
        cx: &mut AcceptContext<'_, '_>,
        args: &ArgParser,
    ) -> impl IntoIterator<Item = Self::Item> {
        parse_color_list(cx, args)
    }
}
