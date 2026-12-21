# Economy

A small, closed-ledger economy designed to create individual circumstances rather than to model macroeconomics.

## Money conservation
Money is stored in integer cents. Every movement goes through `economy::transfer` (never overdraws) or `pay_exact`. Four kinds of account exist: residents, businesses, the town **treasury**, and the **external sector** (the outside world: wholesale suppliers, investors, visitors, export customers, distant shops). The sum across all four is fixed at world creation and checked as an invariant. Money enters town only from the external sector (exports, visitor spending, newcomers' savings, God Mode grants) and leaves only to it (wholesale purchases, outside spending, dividends to outside owners, residents who move away).

## Flows
| Flow | From → To |
|---|---|
| Wages (paid at midnight for minutes actually worked), income tax withheld | business or treasury → resident → treasury |
| Rent per household per day, split among adults (richer members cover poorer ones) | resident → treasury |
| Unemployment benefit, pensions | treasury → resident |
| Meals, groceries, books | resident → business |
| Visitor sales (hourly, needs staff on shift and stock) | external → business |
| Export work (offices, workshops; per hour worked × skill × demand × business climate) | external → business |
| Wholesale restocking before opening (limited by cash and the food-supply setting) | business → external |
| Dividends: resident owners take half of cash above a reserve; outside-owned firms remit to head office | business → resident / external |
| Park upkeep; treasury surplus above a reserve is spent on outside services | treasury → external |
| Outside spending by residents with large savings (1% per day above $5,000) | resident → external |

## Businesses
Each has a kind, building, owner (a resident or outside investors), cash, stock, price, wage, staff and target headcount, applicants, a 28-day ledger, quality and a distress counter.
- **Selling needs staff:** a shop sells only while an employee is at work inside, so understaffing visibly closes counters.
- **Pricing:** shops raise prices after selling out and cut them when stock piles up.
- **Hiring:** every morning at 07:00 businesses pick from job-board applicants, weighing skill, reputation, vocation, the owner's and staff's feelings about the applicant, and whether they were fired there before.
- **Labour market:** unfilled positions raise the offered wage (and current staff's pay) up to 1.7× base; full staffing lets it drift back.
- **Growth:** profitable, busy businesses add a position; export headcount is capped by outside demand.
- **Distress:** losing money or unable to cover a day's payroll adds distress; after six days staff are laid off (lowest attendance and the owner's least-liked first); after twelve days with little cash the business **closes**, everyone loses their job, the owner's remaining cash returns to them and the shopfront becomes vacant.
- **Unpaid wages:** if payroll can't be met, staff are paid pro rata, remember it and grow less satisfied.

## Residents' choices
- Look for work at the Town Hall job board; switch for at least 5% more pay; quit when deeply unhappy (often because of a rival at work) and they can afford to.
- Eat at home (cheap) or out (company, pleasure, price-sensitive when stressed or saving).
- Downsize to cheaper housing when rent burden is high or they fall into arrears; eviction after a week of arrears above five days' rent, then relocation, moving in with a trusted friend or relative, or leaving town.
- Open a business when ambitious, risk-tolerant, holding at least $3,800 and a shopfront is free: they choose the type the town lacks most (plus their vocation), invest most of their savings, and become owner-managers.
- Leave town after weeks of unemployment with little money.

## Experiment parameters (Laboratory)
Rent multiplier, wage level, income tax, unemployment benefit, pension, wholesale food supply, wholesale prices, outside demand, immigration rate, population cap, newcomer sociability, public spending. Every change is logged as an intervention event.

## What it produces (measured)
Across several seeds and 60–224 virtual days: shops failing and new ones opening, layoffs, evictions and relocations, wage rises at understaffed businesses, rising stress under a tripled rent (test `housing_pressure_causes_arrears_and_moves`), and re-employment of laid-off workers through the job board (test `business_closure_affects_workers`). Over four virtual years savings rise slowly and the wealth Gini settles around 0.4.

These are properties of a toy model, not predictions about real economies.

## v0.9.5 additions
- **Home ownership.** Residents can buy their home from the treasury (price about 380 days of rent for a house, 320 for a flat). Owners pay 12% upkeep to the outside world instead of rent.
- **Order of payments.** Pensions and benefits are paid before rent. Previously rent came first, which evicted hundreds of single retirees in long runs; there have been zero evictions in 20- and 40-year runs since.
- **Affordable moves.** Households move to homes they can sustain from income, and retirees can move in with family.
- **Labour market.** Employment is reported as employed ÷ (employed + unemployed adults). Children are counted separately. Outside demand grows with spare labour, and sustained unemployment attracts outside investment.
- **Business explanations.** Every business shows plain sentences computed from its books: profit over the last week, customer trend, dependence on visitors, wage share, competitors and prices, quality, staff shortages, distress and how long its cash will last.
- **Employment shock** (God Mode): closes a chosen share (5–80%) of private businesses, largest employers first.
