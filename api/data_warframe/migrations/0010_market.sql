-- Lista de itens do warframe.market (api.warframe.market/v2/items): é a fonte de quais
-- itens são trocáveis, já que a DE não publica isso. `game_ref` é o uniqueName da DE.
CREATE TABLE market_items (
    slug     text PRIMARY KEY,  -- warframe.market/items/<slug>
    game_ref text,
    name_en  text NOT NULL
);
CREATE INDEX market_items_game_ref_idx ON market_items (game_ref);
CREATE INDEX market_items_name_idx ON market_items (lower(name_en));

-- uniqueName da DE (item, parte ou mod) -> página no market. Recalculado a cada
-- sincronização: as partes de warframe Prime são trocadas como o blueprint delas, então
-- o componente herda a página do blueprint que o fabrica (ExportRecipes).
CREATE TABLE market_links (
    unique_name text PRIMARY KEY,
    slug        text NOT NULL
);
