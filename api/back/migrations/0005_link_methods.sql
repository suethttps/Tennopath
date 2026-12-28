-- Uma conta pode ter as duas formas de entrar. O link do e-mail também serve para pôr um
-- e-mail numa conta que já existe: aí ele leva o id da conta que pediu.
ALTER TABLE login_tokens
    ADD COLUMN account_id bigint REFERENCES accounts ON DELETE CASCADE;
