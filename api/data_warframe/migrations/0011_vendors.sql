-- Names of what the vendors sell and the other tables do not have: cosmetics, decorations,
-- glyphs, relics... From DE's exports, with `/StoreItems` taken out of the uniqueName, because
-- the stock and the exports put it in different places.
CREATE TABLE store_names (
    unique_name text NOT NULL,
    locale      text NOT NULL,
    export      text NOT NULL,
    name        text NOT NULL,
    PRIMARY KEY (unique_name, locale)
);
CREATE INDEX store_names_export_idx ON store_names (export, locale);

-- Last stock read from each source (`world` = DE's worldState, `acrithis` = the wiki).
CREATE TABLE vendor_stock (
    source     text PRIMARY KEY,
    data       jsonb NOT NULL,
    fetched_at timestamptz NOT NULL DEFAULT now()
);
