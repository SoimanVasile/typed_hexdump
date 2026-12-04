use proc_macro::{TokenStream};
use proc_macro2::{Ident, Span};
use proc_macro_crate::{FoundCrate, crate_name};
use quote::quote;
use syn::{Data, DeriveInput, Fields, Type};

mod check_attr;

#[proc_macro_derive(TypedHexDump)]
pub fn hex_dump_derive_macro(input: TokenStream) -> TokenStream{
    
    let ast: DeriveInput = syn::parse(input).unwrap();
    
    match impl_hex_dump_macro(&ast){
        Ok(t) => t.into(),
        Err(e) => e.to_compile_error().into(),
    }
}

fn impl_hex_dump_macro(input: &DeriveInput) -> syn::Result<proc_macro2::TokenStream>{
    
    let typed_hexdump_path = match crate_name("typed-hexdump") {
        Ok(FoundCrate::Itself) => quote!(crate),
        Ok(FoundCrate::Name(name)) => {
            let ident = Ident::new(&name, Span::call_site());
            quote!(::#ident)
        }
        Err(_) => quote!(::typed_hexdump),
    };
    let core_path = quote!(#typed_hexdump_path::typed_hexdump_core);

    check_attr::check_c_packed(input)?;


    let fields = match &input.data{
        Data::Struct(e) => match &e.fields{
            Fields::Named(f) => &f.named,
            _ => return Err(syn::Error::new_spanned(&input.ident, "HexDump can only derive field known structs")),
        }

        _ => return Err(syn::Error::new_spanned(&input.ident, "HexDump can only be derived foer structs!"))
    };

    
    let mut offset: usize = 0;
    let mut self_size: usize = 0;
    let entries = fields
        .iter()
        .map(|field| -> syn::Result<proc_macro2::TokenStream> {
            let ident = field.ident.as_ref().unwrap();
            let ty = &field.ty;
            let size;

            let primitive_type = match ty {
                Type::Path(p) => p
                    .path
                    .segments
                    .last()
                    .map(|s| s.ident.to_string())
                    .ok_or_else(|| syn::Error::new_spanned(ty, "couldn't find the type"))?,
                _ => return Err(syn::Error::new_spanned(ty, "unsupported field type")),
            };

            let struct_type = match primitive_type.as_str() {
                "u8"  => { size = 1; quote! { #core_path::struct_type::StructType::U8 }} ,
                "u16" => { size = 2; quote! { #core_path::struct_type::StructType::U16 }},
                "u32" => { size = 4; quote! { #core_path::struct_type::StructType::U32 }},
                "u64" => { size = 8; quote! { #core_path::struct_type::StructType::U64 }},
                "i8"  => { size = 1; quote! { #core_path::struct_type::StructType::I8 }},
                "i16" => { size = 2; quote! { #core_path::struct_type::StructType::I16 }},
                "i32" => { size = 4; quote! { #core_path::struct_type::StructType::I32 }},
                "i64" => { size = 8; quote! { #core_path::struct_type::StructType::I64 }},
                "f32" => { size = 4; quote! { #core_path::struct_type::StructType::F32 }},
                "f64" => { size = 8; quote! { #core_path::struct_type::StructType::F64 }},
                _ => return Err(syn::Error::new_spanned(ty, "unsupported field type")),
            };

            offset += size;
            self_size += size;
            
            Ok(quote! {
                #core_path::hex_dump_field_info::FieldInfo {
                    name: stringify!(#ident),
                    type_field: #struct_type,
                    offset: #offset - #size,
                }
            })
        })
        .collect::<syn::Result<Vec<_>>>()?;

    let name = &input.ident;
    Ok(quote! {
        impl #typed_hexdump_path::hex_dump_trait::HexDump for #name{
            const FIELDS: &'static [#core_path::hex_dump_field_info::FieldInfo] = &[
                #(#entries),*
            ];
            const SELF_SIZE: usize = #self_size;
        }
    })
}
