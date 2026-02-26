-- Bill.com Wasm FDW MVP usage sketch
-- Adjust object names/options once package publish/install details are finalized.

-- 1) Create private schema
create schema if not exists fdw_vendor;

-- 2) Create foreign server (wrapper and options depend on installed Wasm package name)
-- Example only:
-- create server billcom_server foreign data wrapper wrappers_wasm options (
--   fdw_package_url '<published-wasm-package-url>',
--   fdw_package_name 'cameronkennethstrong:billcom-fdw',
--   api_url 'https://api.bill.com/api/v2',
--   auth_token '<vault-backed-token-or-session>'
-- );

-- 3) Create foreign table mapping
-- create foreign table fdw_vendor.billcom_vendors (
--   id text,
--   name text,
--   email text,
--   updated_at timestamptz,
--   attrs jsonb
-- ) server billcom_server options (
--   endpoint 'vendors'
-- );
