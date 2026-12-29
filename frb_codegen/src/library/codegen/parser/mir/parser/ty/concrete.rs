use crate::codegen::generator::codec::structs::CodecMode;
use crate::codegen::ir::mir::func::MirFuncOwnerInfo;
use crate::codegen::ir::mir::ty::boxed::MirTypeBoxed;
use crate::codegen::ir::mir::ty::dart_opaque::MirTypeDartOpaque;
use crate::codegen::ir::mir::ty::delegate::{
    MirTypeDelegate, MirTypeDelegateMap, MirTypeDelegateSet, MirTypeDelegateStreamSink,
    MirTypeDelegateTime,
};
use crate::codegen::ir::mir::ty::dynamic::MirTypeDynamic;
use crate::codegen::ir::mir::ty::general_list::mir_list;
use crate::codegen::ir::mir::ty::MirType;
use crate::codegen::ir::mir::ty::MirType::{Boxed, DartOpaque, Delegate, Dynamic};
use crate::codegen::parser::mir::parser::ty::path_data::extract_path_data;
use crate::codegen::parser::mir::parser::ty::unencodable::{splay_segments, SplayedSegment};
use crate::codegen::parser::mir::parser::ty::TypeParserWithContext;
use crate::if_then_some;
use crate::utils::namespace::Namespace;
use anyhow::{bail, Context};
use itertools::Itertools;
use syn::{parse_str, Type};

impl TypeParserWithContext<'_, '_, '_> {
    pub(crate) fn parse_type_path_data_concrete(
        &mut self,
        last_segment: &SplayedSegment,
        splayed_segments: &[SplayedSegment],
    ) -> anyhow::Result<Option<MirType>> {
        let non_last_segments = (splayed_segments.split_last().unwrap().1.iter())
            .map(|segment| segment.0)
            .join("::");

        Ok(Some(match last_segment {
            ("Self", []) => self.parse_type_self()?,

            ("Duration", [])
                if self.match_external_delegate_prefix(&non_last_segments, "Duration", "chrono") =>
            {
                Delegate(MirTypeDelegate::Time(MirTypeDelegateTime::Duration))
            }
            ("NaiveDate", [])
                if self.match_external_delegate_prefix(
                    &non_last_segments,
                    "NaiveDate",
                    "chrono",
                ) =>
            {
                Delegate(MirTypeDelegate::Time(MirTypeDelegateTime::NaiveDate))
            }
            ("NaiveDateTime", [])
                if self.match_external_delegate_prefix(
                    &non_last_segments,
                    "NaiveDateTime",
                    "chrono",
                ) =>
            {
                Delegate(MirTypeDelegate::Time(MirTypeDelegateTime::NaiveDateTime))
            }
            ("DateTime", args)
                if self.match_external_delegate_prefix(&non_last_segments, "DateTime", "chrono") =>
            {
                self.parse_datetime(args)?
            }

            ("Uuid", [])
                if self.match_external_delegate_prefix(&non_last_segments, "Uuid", "uuid") =>
            {
                Delegate(MirTypeDelegate::Uuid)
            }
            ("Value", [])
                if self.match_external_delegate_prefix(&non_last_segments, "Value", "serde_json") =>
            {
                Delegate(MirTypeDelegate::SerdeJsonValue)
            }
            ("String", []) | ("str", []) => Delegate(MirTypeDelegate::String),
            ("char", []) => Delegate(MirTypeDelegate::Char),
            ("Backtrace", []) => Delegate(MirTypeDelegate::Backtrace),

            ("DartAbi", []) => Dynamic(MirTypeDynamic),
            ("DartDynamic", []) => Dynamic(MirTypeDynamic),

            ("DartOpaque", []) => DartOpaque(MirTypeDartOpaque {}),

            ("ZeroCopyBuffer", _) => bail!("`ZeroCopyBuffer<T>` is no longer needed, since zero-copy is automatically utilized, just directly use `T` instead."),
            // (
            //     "ZeroCopyBuffer",
            //     Some(Generic([PrimitiveList(MirTypePrimitiveList { primitive })])),
            // ) => Delegate(MirTypeDelegate::ZeroCopyBufferVecPrimitive(
            //     primitive.clone(),
            // )),

            ("Box", [inner]) => {
                let inner = self.parse_type(inner)?;
                match inner {
                    MirType::RustAutoOpaqueImplicit(ty_raw) => self.transform_rust_auto_opaque(
                        &ty_raw,
                        |raw| format!("Box<{raw}>"),
                    )?,
                    _ => Boxed(MirTypeBoxed {
                        exist_in_real_api: true,
                        inner: Box::new(inner),
                    })
                }
            },

            ("Vec", [element]) => mir_list(self.parse_type(element)?, true),

            ("HashMap", [key, value]) => {
                self.parse_mir_hash_map(key, value, None)?
            },
            ("HashMap", [key, value, hasher]) => {
                self.parse_mir_hash_map(key, value, Some(hasher))?
            },
            ("HashSet", [inner]) => self.parse_mir_hash_set(inner, None)?,
            ("HashSet", [inner, hasher]) => self.parse_mir_hash_set(inner, Some(hasher))?,

            ("StreamSink", [inner ]) => Delegate(MirTypeDelegate::StreamSink(MirTypeDelegateStreamSink {
                inner_ok: Box::new(self.parse_type(inner)?),
                inner_err: stream_sink_err_type(),
                codec: self.context.default_stream_sink_codec,
            })),
            ("StreamSink", [inner, codec ]) => Delegate(MirTypeDelegate::StreamSink(MirTypeDelegateStreamSink {
                inner_ok: Box::new(self.parse_type(inner)?),
                inner_err: stream_sink_err_type(),
                codec: parse_stream_sink_codec(codec)?,
            })),

            _ => return Ok(None),
        }))
    }

    fn parse_mir_hash_map(
        &mut self,
        key: &Type,
        value: &Type,
        hasher: Option<&Type>,
    ) -> anyhow::Result<MirType> {
        let key = self.parse_type(key)?;
        let value = self.parse_type(value)?;
        let hasher = hasher.map(|hasher| self.parse_type(hasher)).transpose()?;

        Ok(Delegate(MirTypeDelegate::Map(MirTypeDelegateMap {
            key: Box::new(key.clone()),
            value: Box::new(value.clone()),
            hasher: hasher.map(Box::new),
            element_delegate: self.create_mir_record(vec![key, value]),
        })))
    }

    fn parse_mir_hash_set(
        &mut self,
        inner: &Type,
        hasher: Option<&Type>,
    ) -> anyhow::Result<MirType> {
        let hasher = hasher.map(|hasher| self.parse_type(hasher)).transpose()?;
        Ok(Delegate(MirTypeDelegate::Set(MirTypeDelegateSet {
            inner: Box::new(self.parse_type(inner)?),
            hasher: hasher.map(Box::new),
        })))
    }

    fn parse_type_self(&mut self) -> anyhow::Result<MirType> {
        if self.context.forbid_type_self {
            bail!("{}", ERROR_MESSAGE_FORBID_TYPE_SELF);
        }

        let enum_or_struct_name = if_then_some!(
            let MirFuncOwnerInfo::Method(info) = self.context.owner.as_ref().context("owner is null")?,
            info.owner_ty_name().context("owner_ty_name is null")?.name.clone()
        ).context("name is null")?;
        self.parse_type(&parse_str::<Type>(&enum_or_struct_name)?)
    }

    // the function signature is not covered while the whole body is covered - looks like a bug in coverage tool
    // frb-coverage:ignore-start
    fn parse_datetime(&mut self, args: &[Type]) -> anyhow::Result<MirType> {
        // frb-coverage:ignore-end
        let inner = self.parse_type(&args[0])?;
        if let MirType::RustAutoOpaqueImplicit(inner) = &inner {
            return Ok(match splay_segments(&inner.raw.segments).last().unwrap() {
                ("Utc", []) => Delegate(MirTypeDelegate::Time(MirTypeDelegateTime::Utc)),
                ("Local", []) => Delegate(MirTypeDelegate::Time(MirTypeDelegateTime::Local)),
                // This will stop the whole generator and tell the users, so we do not care about testing it
                // frb-coverage:ignore-start
                _ => bail!("Invalid DateTime generic: {args:?}"),
            });
        }
        bail!("Invalid DateTime generic: {args:?}")
        // frb-coverage:ignore-end
    }

    fn match_external_delegate_prefix(
        &self,
        non_last_segments: &str,
        type_name: &str,
        external_crate: &str,
    ) -> bool {
        non_last_segments == external_crate
            || (non_last_segments.is_empty()
                && !self.has_src_type_outside_crate(type_name, external_crate))
    }

    fn has_src_type_outside_crate(&self, name: &str, external_crate: &str) -> bool {
        let is_outside = |namespace: &Namespace| namespace.crate_name().raw() != external_crate;
        self.inner
            .src_structs
            .get(name)
            .is_some_and(|x| is_outside(&x.name.namespace))
            || self
                .inner
                .src_enums
                .get(name)
                .is_some_and(|x| is_outside(&x.name.namespace))
            || self
                .inner
                .src_traits
                .get(name)
                .is_some_and(|x| is_outside(&x.name.namespace))
    }
}

fn parse_stream_sink_codec(codec: &Type) -> anyhow::Result<CodecMode> {
    let path = if_then_some!(let Type::Path(path) = codec, path).unwrap();
    let segments = extract_path_data(&path.path)?;
    let ident = &segments.last().unwrap().ident;
    let ident_stripped = ident.strip_suffix("Codec").unwrap();
    (ident_stripped.parse()).with_context(|| format!("raw: {ident_stripped}"))
}

fn stream_sink_err_type() -> Box<MirType> {
    Box::new(MirType::Delegate(MirTypeDelegate::AnyhowException))
}

pub(crate) const ERROR_MESSAGE_FORBID_TYPE_SELF: &str = "ERROR_MESSAGE_FORBID_TYPE_SELF";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codegen::ir::early_generator::pack::IrEarlyGeneratorPack;
    use crate::codegen::ir::hir::flat::pack::HirFlatPack;
    use crate::codegen::ir::hir::flat::struct_or_enum::HirFlatStructOrEnum;
    use crate::codegen::ir::hir::flat::traits::HirFlatTrait;
    use crate::codegen::ir::hir::misc::visibility::HirVisibility;
    use crate::codegen::ir::mir::ty::enumeration::{MirEnumIdent, MirTypeEnumRef};
    use crate::codegen::ir::mir::ty::rust_opaque::RustOpaqueCodecMode;
    use crate::codegen::ir::mir::ty::structure::{MirStructIdent, MirTypeStructRef};
    use crate::codegen::parser::mir::parser::attribute::FrbAttributes;
    use crate::codegen::parser::mir::parser::ty::{TypeParser, TypeParserParsingContext};
    use crate::codegen::parser::mir::ParseMode;
    use crate::utils::namespace::NamespacedName;
    use syn::parse_quote;

    fn test_context() -> TypeParserParsingContext {
        TypeParserParsingContext {
            initiated_namespace: Namespace::new_raw("crate::api".into()),
            func_attributes: FrbAttributes::parse(&[]).unwrap(),
            struct_or_enum_attributes: None,
            rust_output_path_namespace: Namespace::new_raw("crate::frb_generated".into()),
            default_stream_sink_codec: CodecMode::Dco,
            default_rust_opaque_codec: RustOpaqueCodecMode::Nom,
            owner: None,
            enable_lifetime: false,
            type_64bit_int: false,
            forbid_type_self: false,
            parse_mode: ParseMode::Normal,
        }
    }

    fn hir_enum(
        namespace: &str,
        name: &str,
        src: syn::ItemEnum,
    ) -> HirFlatStructOrEnum<syn::ItemEnum> {
        HirFlatStructOrEnum {
            name: NamespacedName::new(Namespace::new_raw(namespace.into()), name.into()),
            visibility: HirVisibility::Public,
            sources: vec![],
            mirror: false,
            src,
        }
    }

    fn hir_struct(
        namespace: &str,
        name: &str,
        src: syn::ItemStruct,
    ) -> HirFlatStructOrEnum<syn::ItemStruct> {
        HirFlatStructOrEnum {
            name: NamespacedName::new(Namespace::new_raw(namespace.into()), name.into()),
            visibility: HirVisibility::Public,
            sources: vec![],
            mirror: false,
            src,
        }
    }

    fn hir_trait(namespace: &str, name: &str) -> HirFlatTrait {
        HirFlatTrait {
            name: NamespacedName::new(Namespace::new_raw(namespace.into()), name.into()),
            attrs: vec![],
            sources: vec![],
        }
    }

    /// Resolves unqualified `Value` to a user-defined enum while keeping `serde_json::Value`.
    #[test]
    fn unqualified_value_uses_local_enum_and_preserves_qualified_serde_json_value() {
        let ir_pack = IrEarlyGeneratorPack {
            hir_flat_pack: HirFlatPack {
                enums: vec![hir_enum(
                    "crate::models::value",
                    "Value",
                    parse_quote!(
                        pub enum Value {
                            Int(i32),
                            Text(String),
                        }
                    ),
                )],
                structs: vec![hir_struct(
                    "crate::models::events",
                    "Update",
                    parse_quote!(
                        pub struct Update {
                            pub value: Value,
                        }
                    ),
                )],
                ..Default::default()
            },
            ..Default::default()
        };
        let context = test_context();
        let mut type_parser = TypeParser::new_from_pack(&ir_pack);

        let local_value = type_parser
            .parse_type(&parse_quote!(Value), &context)
            .unwrap();
        let qualified_json = type_parser
            .parse_type(&parse_quote!(serde_json::Value), &context)
            .unwrap();
        let update_struct = type_parser
            .parse_type(&parse_quote!(Update), &context)
            .unwrap();

        let expected_value = MirType::EnumRef(MirTypeEnumRef {
            ident: MirEnumIdent(NamespacedName::new(
                Namespace::new_raw("crate::models::value".into()),
                "Value".into(),
            )),
            is_exception: false,
        });
        let expected_update_ident = MirStructIdent(NamespacedName::new(
            Namespace::new_raw("crate::models::events".into()),
            "Update".into(),
        ));
        assert_eq!(local_value, expected_value);
        assert_eq!(
            qualified_json,
            MirType::Delegate(MirTypeDelegate::SerdeJsonValue)
        );
        assert_eq!(
            update_struct,
            MirType::StructRef(MirTypeStructRef {
                ident: expected_update_ident.clone(),
                is_exception: false,
            })
        );
        let (struct_pool, _, _) = type_parser.consume();
        let update = &struct_pool[&expected_update_ident];
        assert_eq!(update.fields[0].ty, expected_value);
    }

    /// Resolves unqualified `Value` to a user-defined struct or trait.
    #[test]
    fn unqualified_value_uses_local_struct_or_trait_when_defined() {
        let context = test_context();

        let struct_pack = IrEarlyGeneratorPack {
            hir_flat_pack: HirFlatPack {
                structs: vec![hir_struct(
                    "crate::models",
                    "Value",
                    parse_quote!(
                        pub struct Value {
                            pub raw: i32,
                        }
                    ),
                )],
                ..Default::default()
            },
            ..Default::default()
        };
        let mut struct_parser = TypeParser::new_from_pack(&struct_pack);
        assert!(matches!(
            struct_parser
                .parse_type(&parse_quote!(Value), &context)
                .unwrap(),
            MirType::StructRef(_)
        ));
        assert_eq!(
            struct_parser
                .parse_type(&parse_quote!(serde_json::Value), &context)
                .unwrap(),
            MirType::Delegate(MirTypeDelegate::SerdeJsonValue)
        );

        let trait_pack = IrEarlyGeneratorPack {
            hir_flat_pack: HirFlatPack {
                traits: vec![hir_trait("crate::models", "Value")],
                ..Default::default()
            },
            ..Default::default()
        };
        let mut trait_parser = TypeParser::new_from_pack(&trait_pack);
        assert!(matches!(
            trait_parser
                .parse_type(&parse_quote!(Value), &context)
                .unwrap(),
            MirType::TraitDef(_)
        ));
        assert_eq!(
            trait_parser
                .parse_type(&parse_quote!(serde_json::Value), &context)
                .unwrap(),
            MirType::Delegate(MirTypeDelegate::SerdeJsonValue)
        );
    }

    /// Preserves unqualified external delegates when no shadowing user type exists.
    #[test]
    fn unqualified_external_delegates_resolve_when_not_shadowed() {
        let ir_pack = IrEarlyGeneratorPack::default();
        let context = test_context();
        let mut type_parser = TypeParser::new_from_pack(&ir_pack);

        assert_eq!(
            type_parser
                .parse_type(&parse_quote!(Value), &context)
                .unwrap(),
            MirType::Delegate(MirTypeDelegate::SerdeJsonValue)
        );
        assert_eq!(
            type_parser
                .parse_type(&parse_quote!(Duration), &context)
                .unwrap(),
            MirType::Delegate(MirTypeDelegate::Time(MirTypeDelegateTime::Duration))
        );
        assert_eq!(
            type_parser
                .parse_type(&parse_quote!(NaiveDate), &context)
                .unwrap(),
            MirType::Delegate(MirTypeDelegate::Time(MirTypeDelegateTime::NaiveDate))
        );
        assert_eq!(
            type_parser
                .parse_type(&parse_quote!(NaiveDateTime), &context)
                .unwrap(),
            MirType::Delegate(MirTypeDelegate::Time(MirTypeDelegateTime::NaiveDateTime))
        );
        assert_eq!(
            type_parser
                .parse_type(&parse_quote!(DateTime<Utc>), &context)
                .unwrap(),
            MirType::Delegate(MirTypeDelegate::Time(MirTypeDelegateTime::Utc))
        );
        assert_eq!(
            type_parser
                .parse_type(&parse_quote!(Uuid), &context)
                .unwrap(),
            MirType::Delegate(MirTypeDelegate::Uuid)
        );
    }

    /// Resolves unqualified `chrono` and `uuid` names to local types while keeping qualified paths.
    #[test]
    fn unqualified_chrono_and_uuid_names_use_local_types_when_defined() {
        let ir_pack = IrEarlyGeneratorPack {
            hir_flat_pack: HirFlatPack {
                structs: vec![
                    hir_struct(
                        "crate::models",
                        "Duration",
                        parse_quote!(
                            pub struct Duration {
                                pub secs: u64,
                            }
                        ),
                    ),
                    hir_struct(
                        "crate::models",
                        "DateTime",
                        parse_quote!(
                            pub struct DateTime {
                                pub year: i32,
                            }
                        ),
                    ),
                    hir_struct(
                        "crate::models",
                        "Uuid",
                        parse_quote!(
                            pub struct Uuid {
                                pub raw: String,
                            }
                        ),
                    ),
                ],
                ..Default::default()
            },
            ..Default::default()
        };
        let context = test_context();
        let mut type_parser = TypeParser::new_from_pack(&ir_pack);

        assert!(matches!(
            type_parser
                .parse_type(&parse_quote!(Duration), &context)
                .unwrap(),
            MirType::StructRef(_)
        ));
        assert!(matches!(
            type_parser
                .parse_type(&parse_quote!(DateTime), &context)
                .unwrap(),
            MirType::StructRef(_)
        ));
        assert!(matches!(
            type_parser
                .parse_type(&parse_quote!(Uuid), &context)
                .unwrap(),
            MirType::StructRef(_)
        ));

        assert_eq!(
            type_parser
                .parse_type(&parse_quote!(chrono::Duration), &context)
                .unwrap(),
            MirType::Delegate(MirTypeDelegate::Time(MirTypeDelegateTime::Duration))
        );
        assert_eq!(
            type_parser
                .parse_type(&parse_quote!(chrono::DateTime<chrono::Utc>), &context)
                .unwrap(),
            MirType::Delegate(MirTypeDelegate::Time(MirTypeDelegateTime::Utc))
        );
        assert_eq!(
            type_parser
                .parse_type(&parse_quote!(uuid::Uuid), &context)
                .unwrap(),
            MirType::Delegate(MirTypeDelegate::Uuid)
        );
    }

    /// Keeps the built-in delegate when the parsed HIR definition comes from the same external crate.
    #[test]
    fn external_delegate_is_not_shadowed_by_definition_from_same_crate() {
        let ir_pack = IrEarlyGeneratorPack {
            hir_flat_pack: HirFlatPack {
                enums: vec![hir_enum(
                    "serde_json::value",
                    "Value",
                    parse_quote!(
                        pub enum Value {
                            Null,
                        }
                    ),
                )],
                ..Default::default()
            },
            ..Default::default()
        };
        let context = test_context();
        let mut type_parser = TypeParser::new_from_pack(&ir_pack);

        assert_eq!(
            type_parser
                .parse_type(&parse_quote!(Value), &context)
                .unwrap(),
            MirType::Delegate(MirTypeDelegate::SerdeJsonValue)
        );
    }
}
