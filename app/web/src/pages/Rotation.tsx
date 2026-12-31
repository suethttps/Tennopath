import { useEffect, useState, type ReactNode } from 'react'
import { api } from '../api'
import { AlertsPanel } from '../components/Alerts'
import { WikiLink } from '../components/WikiLink'
import { useAsync } from '../components/ui'
import { langTag, t, tr } from '../lib/i18n'
import { displayName } from '../lib/names'
import { progress, useProgress } from '../lib/progress'
import {
  ACRITHIS_DAILY, CURRENCY, DAY, PALLADINO, TESHIN_FIXED, WEEK, YONTA_ONCE, YONTA_WEEKLY,
  acrithisWeek, bird3Shard, boughtAt, buyKey, countdown, cycleStart, dayStart, isBought, natahgasaWeek, place, teshinItem,
  weekStart, type Offer,
} from '../lib/rotation'
import { formatStat } from '../lib/stats'
import type { CircuitChoice, NatahOffer, Trader, VendorOffer } from '../types'

/** The current time, updated so that countdowns move and stocks renew with the page open. */
function useNow(): number {
  const [now, setNow] = useState(Date.now)
  useEffect(() => {
    const tick = () => setNow(Date.now())
    const timer = setInterval(tick, 30_000)
    // a tab in the background may have its timers paused
    document.addEventListener('visibilitychange', tick)
    return () => {
      clearInterval(timer)
      document.removeEventListener('visibilitychange', tick)
    }
  }, [])
  return now
}

/** `/rotation`: what each vendor has now and what the player already bought. */
export default function Rotation() {
  const now = useNow()
  // the stock is read again every 10 minutes and when the week turns
  const { data, error } = useAsync(() => api.vendors(), [Math.floor(now / 600_000)])
  const week = weekStart(now) + WEEK - now
  const reported = acrithisWeek(data?.acrithis, now)
  const circuit = data?.circuit.find((w) => w.activation <= now && now < w.expiry)
  const next = [1, 2, 3].map((n) => tr(teshinItem(now, n).name)).join(' → ')
  const natahgasa = natahgasaWeek(data?.natahgasa, now)
  const waiting = error
    ? t('Não foi possível ler o estoque agora.', 'Could not read the stock right now.')
    : data
      ? t('Esperando o estoque novo.', 'Waiting for the new stock.')
      : t('Carregando…', 'Loading…')
  return (
    <>
      <div className="page-head">
        <div>
          <div className="kicker">{t('Vendedores', 'Vendors')}</div>
          <h1>{t('Rotação', 'Rotation')}</h1>
          <p>
            {t(
              'Marque o que já comprou. As marcas somem sozinhas quando o estoque de cada vendedor renova.',
              'Check what you already bought. The marks go away by themselves when each vendor’s stock renews.',
            )}
          </p>
        </div>
      </div>
      <AlertsPanel />
      <div className="vendors">
        <div>
          <Vendor name="Teshin" wiki="The Steel Path" where={t('Qualquer Relay', 'Any Relay')} currency={tr(CURRENCY.teshin)} renews={week}>
            <Offers vendor="teshin" offers={[teshinItem(now)]} now={now} note={t('item da semana', 'item of the week')} />
            <Offers vendor="teshin" offers={TESHIN_FIXED.filter((o) => o.every === 'week')} now={now} />
            <p className="muted">
              {t('Próximas semanas:', 'Next weeks:')} {next}
            </p>
            <Once vendor="teshin" offers={TESHIN_FIXED.filter((o) => o.every === 'once')} now={now} />
          </Vendor>

          <Vendor name="Palladino" where={t('Vigia de Ferro', 'Iron Wake')} currency={tr(CURRENCY.palladino)} renews={week}>
            <Offers vendor="palladino" offers={PALLADINO} now={now} />
          </Vendor>

          <Vendor name="Acrithis" where="Duviri, Dormizone" currency={tr(CURRENCY.acrithis)} renews={week}>
            <Offers vendor="acrithis" offers={reported.offers} now={now} />
            <p className="muted">
              {reported.known
                ? t('Os 5 desta semana, informados por jogadores na wiki.', 'This week’s 5, reported by players on the wiki.')
                : t(
                    'Ela tem 5 destes por semana. Ninguém informou na wiki quais são os de agora.',
                    'She has 5 of these each week. Nobody has reported the current ones on the wiki yet.',
                  )}
            </p>
            <h3>
              {t('Do dia', 'Daily')} <Renews ms={dayStart(now) + DAY - now} />
            </h3>
            <Offers vendor="acrithis" offers={ACRITHIS_DAILY} now={now} />
          </Vendor>

          <Vendor name="Bird 3" where={t('Sanctum Anatomica, Deimos', 'Sanctum Anatomica, Deimos')} currency={tr(CURRENCY.bird3)} renews={week}>
            <Offers vendor="bird3" offers={[bird3Shard(now)]} now={now} note={t('fragmento da semana, Rank 5', 'shard of the week, Rank 5')} />
            <p className="muted">
              {t('Próximas semanas:', 'Next weeks:')} {[1, 2].map((n) => tr(bird3Shard(now, n).name)).join(' → ')}
            </p>
          </Vendor>

        </div>
        <div>
          <Vendor name="Archimedean Yonta" where="Chrysalith, Zariman" currency={tr(CURRENCY.yontaKuva)} renews={week}>
            <Offers vendor="yonta" offers={YONTA_WEEKLY} now={now} />
            <Once vendor="yonta" offers={YONTA_ONCE} now={now} currency={tr(CURRENCY.yonta)} />
          </Vendor>

          <Vendor name={t('O Circuito', 'The Circuit')} wiki="The Circuit" where="Duviri" renews={circuit && circuit.expiry - now}>
            {circuit ? (
              <>
                <h3>{t('Normal: escolha 1 warframe', 'Normal: pick 1 warframe')}</h3>
                <Choices choices={circuit.normal} since={circuit.activation} />
                <h3>{t('Steel Path: escolha 2 Incarnon', 'Steel Path: pick 2 Incarnon')}</h3>
                <Choices choices={circuit.hard} since={circuit.activation} />
              </>
            ) : (
              <p className="muted">{waiting}</p>
            )}
          </Vendor>

          <Vendor name="Natahgasa" where={t('Natahgasa, Tau', 'Natahgasa, Tau')} currency={tr(CURRENCY.natahgasa)} renews={week}>
            {natahgasa ? (
              <>
                <NatahStock offers={natahgasa.offers} since={weekStart(now)} />
                <p className="muted">
                  {t(
                    'As ofertas e os preços desta semana, informados por jogadores na wiki. Precisa do Rank 5 com a Aliança Fornax.',
                    'This week’s offers and prices, reported by players on the wiki. Requires Rank 5 with the Fornax Alliance.',
                  )}
                </p>
              </>
            ) : (
              <p className="muted">
                {data
                  ? t(
                      'Ela sorteia 9 ofertas e os preços toda semana. Ninguém informou na wiki as de agora.',
                      'She draws 9 offers and their prices every week. Nobody has reported the current ones on the wiki yet.',
                    )
                  : waiting}
              </p>
            )}
          </Vendor>

          <BaroCard trader={data?.baro} now={now} waiting={waiting} />
          <VarziaCard trader={data?.varzia} now={now} waiting={waiting} />
        </div>
      </div>
      <p className="note">
        {t(
          'Estoque de Baro, Varzia e do Circuito, e os nomes dos itens: Digital Extremes. Listas dos outros vendedores e os relatos da Acrithis e da Natahgasa: ',
          'Baro’s, Varzia’s and The Circuit’s stock, and the item names: Digital Extremes. The other vendors’ lists and the reports for Acrithis and Natahgasa: ',
        )}
        <a href="https://wiki.warframe.com" target="_blank" rel="noopener noreferrer">
          WARFRAME Wiki
        </a>{' '}
        (
        <a href="https://creativecommons.org/licenses/by-nc-sa/3.0/" target="_blank" rel="noopener noreferrer license">
          CC BY-NC-SA 3.0
        </a>
        ).{' '}
        {t('Itens sem limite de compra ficam de fora.', 'Items with no purchase limit are left out.')}
      </p>
    </>
  )
}

function Renews({ ms }: { ms: number }) {
  return (
    <small className="renews">
      {t('renova em', 'renews in')} <b>{countdown(ms)}</b>
    </small>
  )
}

type VendorProps = { name: string; wiki?: string; where?: string; currency?: string; renews?: number; children: ReactNode }

function Vendor({ name, wiki = name, where, currency, renews, children }: VendorProps) {
  return (
    <section className="panel vendor" aria-label={name}>
      <header>
        <h2>{name}</h2>
        {renews !== undefined && <Renews ms={renews} />}
        <p className="muted">
          {[where, currency && `${t('paga com', 'paid with')} ${currency}`].filter(Boolean).join(' · ')} <WikiLink name={wiki} />
        </p>
      </header>
      {children}
    </section>
  )
}

type RowProps = { id: string; name: string; since: number; detail?: ReactNode; price?: string; image?: string | null; showLast?: boolean }

/** One item, with its checkbox. `showLast` tells about a purchase from an older visit. */
function Row({ id, name, since, detail, price, image, showLast }: RowProps) {
  const p = useProgress()
  const on = isBought(p, id, since)
  const last = showLast && !on ? boughtAt(p, id) : null
  return (
    <li>
      <label className="node">
        <input type="checkbox" checked={on} onChange={(e) => progress.setBought(id, e.target.checked)} />
        {image && <img src={image} alt="" loading="lazy" width={32} height={32} />}
        <span className="node-name">
          {name}
          {detail && <small>{detail}</small>}
          {last !== null && (
            <small>
              {t('comprado em', 'bought on')} {new Date(last).toLocaleDateString(langTag())}
            </small>
          )}
        </span>
        {price && <span className="num">{price}</span>}
      </label>
    </li>
  )
}

function Offers({ vendor, offers, now, note }: { vendor: string; offers: Offer[]; now: number; note?: string }) {
  return (
    <ul className="node-list vendor-list">
      {offers.map((o) => (
        <Row
          key={o.id}
          id={buyKey(vendor, o.id)}
          name={tr(o.name)}
          since={cycleStart(o.every, now)}
          price={o.price && int(Number(o.price))}
          detail={o.limit ? t(`até ${o.limit} por semana`, `up to ${o.limit} per week`) : note}
        />
      ))}
    </ul>
  )
}

/** A long list, closed until asked for, with how many the player has. */
function Folded({ title, keys, since = 0, children }: { title: string; keys: string[]; since?: number; children: ReactNode }) {
  const p = useProgress()
  return (
    <details className="vendor-more">
      <summary>
        {title}{' '}
        <span className="num">
          {keys.filter((k) => isBought(p, k, since)).length}/{keys.length}
        </span>
      </summary>
      {children}
    </details>
  )
}

function Once({ vendor, offers, now, currency }: { vendor: string; offers: Offer[]; now: number; currency?: string }) {
  return (
    <Folded title={t('Compras únicas', 'One-time purchases')} keys={offers.map((o) => buyKey(vendor, o.id))}>
      {currency && (
        <p className="muted">
          {t('Paga com', 'Paid with')} {currency}
        </p>
      )}
      <Offers vendor={vendor} offers={offers} now={now} />
    </Folded>
  )
}

function Choices({ choices, since }: { choices: CircuitChoice[]; since: number }) {
  return (
    <ul className="node-list vendor-list">
      {choices.map((c) => (
        <Row key={c.id} id={buyKey('circuit', c.id)} name={displayName(c)} image={c.image} since={since} />
      ))}
    </ul>
  )
}

const int = (n: number) => formatStat(n, 'int')

function Stock({ vendor, offers, since, price }: { vendor: string; offers: VendorOffer[]; since: number; price: (o: VendorOffer) => string }) {
  return (
    <ul className="node-list vendor-list">
      {offers.map((o) => (
        <Row key={o.id} id={buyKey(vendor, o.id)} name={displayName(o)} image={o.image} since={since} price={price(o)} showLast />
      ))}
    </ul>
  )
}

function NatahStock({ offers, since }: { offers: NatahOffer[]; since: number }) {
  return (
    <ul className="node-list vendor-list">
      {offers.map((o) => (
        <Row
          key={o.id}
          id={buyKey('natahgasa', o.id)}
          name={`${o.quantity > 1 ? `${o.quantity}x ` : ''}${displayName(o)}`}
          image={o.image}
          since={since}
          detail={o.costs.map((c) => `${int(c.amount)} ${t(c.name, c.name_en)}`).join(' + ')}
        />
      ))}
    </ul>
  )
}

type TraderProps = { trader: Trader | null | undefined; now: number; waiting: string }
const where = (trader: Trader | null | undefined) => {
  const text = trader ? place(trader.node) : undefined
  return text && tr(text)
}

function BaroCard({ trader, now, waiting }: TraderProps) {
  const here = trader && trader.activation <= now && now < trader.expiry
  const coming = trader && now < trader.activation
  return (
    <Vendor name="Baro Ki’Teer" wiki="Baro Ki'Teer" where={where(trader)} currency={t('Ducats e créditos', 'Ducats and Credits')}>
      {coming ? (
        <p>
          {t('Chega em', 'Arrives in')} <b>{countdown(trader.activation - now)}</b>{' '}
          <span className="muted">
            ({new Date(trader.activation).toLocaleString(langTag(), { dateStyle: 'short', timeStyle: 'short' })}).{' '}
            {t('O estoque aparece quando ele chegar.', 'His stock shows up when he arrives.')}
          </span>
        </p>
      ) : here && trader.offers.length > 0 ? (
        <>
          <p>
            {t('Vai embora em', 'Leaves in')} <b>{countdown(trader.expiry - now)}</b>
          </p>
          <Stock
            vendor="baro"
            offers={trader.offers}
            since={trader.activation}
            price={(o) => [o.prime && `${int(o.prime)} ducats`, o.regular && `${int(o.regular)} cr`].filter(Boolean).join(' + ')}
          />
        </>
      ) : (
        <p className="muted">{waiting}</p>
      )}
    </Vendor>
  )
}

const aya = (o: VendorOffer) => (o.prime ? `${int(o.prime)} Regal Aya` : o.regular ? `${int(o.regular)} Aya` : '')

function VarziaCard({ trader, now, waiting }: TraderProps) {
  const here = trader && trader.activation <= now && now < trader.expiry
  const always = here ? trader.offers.filter((o) => o.always) : []
  return (
    <Vendor name="Varzia" wiki="Prime Resurgence" where={where(trader)} currency="Aya / Regal Aya" renews={here ? trader.expiry - now : undefined}>
      {here ? (
        <>
          <Stock vendor="varzia" offers={trader.offers.filter((o) => !o.always)} since={trader.activation} price={aya} />
          {always.length > 0 && (
            <Folded title={t('Sempre à venda', 'Always on sale')} keys={always.map((o) => buyKey('varzia', o.id))}>
              <Stock vendor="varzia" offers={always} since={0} price={aya} />
            </Folded>
          )}
        </>
      ) : (
        <p className="muted">{waiting}</p>
      )}
    </Vendor>
  )
}
