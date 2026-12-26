/**
 * Itens dos pacotes de Fundador (Excalibur, Lato e Skana Prime): só vieram nos pacotes de
 * 2012–2013 e não dá mais para conseguir. Ficam escondidos, e fora das contas do que falta,
 * até o jogador revelar (`Progress.founders`, que vai junto com a conta).
 */

/** O que entra no Arsenal: Fundador só se revelado, ou se o jogador já marcou que tem. */
export function withoutFounders<T extends { unique_name: string; founder?: boolean }>(
  items: T[],
  show: boolean,
  marked: Record<string, unknown>,
): T[] {
  return show ? items : items.filter((i) => !i.founder || marked[i.unique_name] !== undefined)
}
