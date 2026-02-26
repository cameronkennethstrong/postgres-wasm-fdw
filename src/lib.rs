#[allow(warnings)]
mod bindings;

use serde_json::Value as JsonValue;

use bindings::{
    exports::supabase::wrappers::routines::Guest,
    supabase::wrappers::{
        http, time,
        types::{Cell, Context, FdwError, FdwResult, OptionsType, Row, TypeOid},
        utils,
    },
};

#[derive(Debug, Default)]
struct BillComFdw {
    base_url: String,
    auth_token: Option<String>,
    src_rows: Vec<JsonValue>,
    src_idx: usize,
}

static mut INSTANCE: *mut BillComFdw = std::ptr::null_mut::<BillComFdw>();

impl BillComFdw {
    fn init_instance() {
        let instance = Self::default();
        unsafe {
            INSTANCE = Box::leak(Box::new(instance));
        }
    }

    fn this_mut() -> &'static mut Self {
        unsafe { &mut (*INSTANCE) }
    }

    fn rows_from_response(payload: JsonValue) -> Result<Vec<JsonValue>, FdwError> {
        if let Some(arr) = payload.as_array() {
            return Ok(arr.to_vec());
        }

        if let Some(obj) = payload.as_object() {
            for key in ["data", "results", "vendors"] {
                if let Some(arr) = obj.get(key).and_then(|v| v.as_array()) {
                    return Ok(arr.to_vec());
                }
            }
        }

        Err("response body is not a supported row array shape".to_string())
    }

    fn value_to_cell(src: &JsonValue, target_type: TypeOid) -> Result<Option<Cell>, FdwError> {
        let cell = match target_type {
            TypeOid::Bool => src.as_bool().map(Cell::Bool),
            TypeOid::I8 => src.as_i64().map(|v| Cell::I8(v as i8)),
            TypeOid::I16 => src.as_i64().map(|v| Cell::I16(v as i16)),
            TypeOid::I32 => src.as_i64().map(|v| Cell::I32(v as i32)),
            TypeOid::I64 => src.as_i64().map(Cell::I64),
            TypeOid::F32 => src.as_f64().map(|v| Cell::F32(v as f32)),
            TypeOid::F64 => src.as_f64().map(Cell::F64),
            TypeOid::Numeric => src.as_f64().map(Cell::Numeric),
            TypeOid::String => {
                if let Some(v) = src.as_str() {
                    Some(Cell::String(v.to_owned()))
                } else if src.is_null() {
                    None
                } else {
                    Some(Cell::String(src.to_string()))
                }
            }
            TypeOid::Date => {
                if let Some(v) = src.as_i64() {
                    Some(Cell::Date(v))
                } else if let Some(v) = src.as_str() {
                    let micros = time::parse_from_rfc3339(v)?;
                    Some(Cell::Date(micros / 1_000_000))
                } else {
                    None
                }
            }
            TypeOid::Timestamp => {
                if let Some(v) = src.as_i64() {
                    Some(Cell::Timestamp(v))
                } else if let Some(v) = src.as_str() {
                    let micros = time::parse_from_rfc3339(v)?;
                    Some(Cell::Timestamp(micros))
                } else {
                    None
                }
            }
            TypeOid::Timestamptz => {
                if let Some(v) = src.as_i64() {
                    Some(Cell::Timestamptz(v))
                } else if let Some(v) = src.as_str() {
                    let micros = time::parse_from_rfc3339(v)?;
                    Some(Cell::Timestamptz(micros))
                } else {
                    None
                }
            }
            TypeOid::Json => Some(Cell::Json(src.to_string())),
            _ => return Err("unsupported Postgres target type".to_string()),
        };

        Ok(cell)
    }
}

impl Guest for BillComFdw {
    fn host_version_requirement() -> String {
        "^0.1.0".to_string()
    }

    fn init(ctx: &Context) -> FdwResult {
        Self::init_instance();
        let this = Self::this_mut();

        let server_opts = ctx.get_options(OptionsType::Server);
        this.base_url = server_opts.require_or("api_url", "https://api.bill.com/api/v2");
        this.auth_token = server_opts.get("auth_token");

        Ok(())
    }

    fn begin_scan(ctx: &Context) -> FdwResult {
        let this = Self::this_mut();

        this.src_rows.clear();
        this.src_idx = 0;

        let table_opts = ctx.get_options(OptionsType::Table);
        let endpoint = table_opts.require_or("endpoint", "vendors");

        let base = this.base_url.trim_end_matches('/');
        let path = endpoint.trim_start_matches('/');
        let mut url = format!("{}/{}", base, path);

        if let Some(limit) = ctx.get_limit() {
            if limit.count() > 0 {
                let sep = if url.contains('?') { '&' } else { '?' };
                url = format!("{}{}limit={}", url, sep, limit.count());
            }
        }

        let mut headers: Vec<(String, String)> = vec![
            ("user-agent".to_owned(), "BillCom Wasm FDW".to_owned()),
            ("accept".to_owned(), "application/json".to_owned()),
        ];

        if let Some(token) = this.auth_token.as_ref() {
            if !token.is_empty() {
                headers.push(("authorization".to_owned(), format!("Bearer {}", token)));
            }
        }

        let req = http::Request {
            method: http::Method::Get,
            url,
            headers,
            body: String::default(),
        };

        let resp = http::get(&req)?;
        if resp.status_code >= 400 {
            return Err(format!("remote HTTP error {}", resp.status_code));
        }

        let payload: JsonValue = serde_json::from_str(&resp.body).map_err(|e| e.to_string())?;
        this.src_rows = Self::rows_from_response(payload)?;

        utils::report_info(&format!("loaded {} rows", this.src_rows.len()));
        Ok(())
    }

    fn iter_scan(ctx: &Context, row: &Row) -> Result<Option<u32>, FdwError> {
        let this = Self::this_mut();

        if this.src_idx >= this.src_rows.len() {
            return Ok(None);
        }

        let src_row = &this.src_rows[this.src_idx];
        for tgt_col in ctx.get_columns() {
            let cell = src_row
                .as_object()
                .and_then(|obj| obj.get(&tgt_col.name()))
                .map(|src| Self::value_to_cell(src, tgt_col.type_oid()))
                .transpose()?;

            row.push(cell.as_ref());
        }

        this.src_idx += 1;
        Ok(Some(0))
    }

    fn re_scan(_ctx: &Context) -> FdwResult {
        Err("re_scan on foreign table is not supported".to_string())
    }

    fn end_scan(_ctx: &Context) -> FdwResult {
        let this = Self::this_mut();
        this.src_rows.clear();
        this.src_idx = 0;
        Ok(())
    }

    fn begin_modify(_ctx: &Context) -> FdwResult {
        Err("modify on foreign table is not supported".to_string())
    }

    fn insert(_ctx: &Context, _row: &Row) -> FdwResult {
        Ok(())
    }

    fn update(_ctx: &Context, _rowid: Cell, _row: &Row) -> FdwResult {
        Ok(())
    }

    fn delete(_ctx: &Context, _rowid: Cell) -> FdwResult {
        Ok(())
    }

    fn end_modify(_ctx: &Context) -> FdwResult {
        Ok(())
    }
}

bindings::export!(BillComFdw with_types_in bindings);
