// Terms of use and refund policy (/terms, /termos, /refunds, /reembolso).
// Plain language on purpose. The owner and a lawyer approve every change
// before it ships (plan v0.3, SW0); keep `updated` in step with the text.
// Payments go through Stripe (owner's decision, 2026-12-06).
import { CONTACT, type Lang } from "./i18n";

export type Section = readonly [heading: string, paragraphs: readonly string[]];
export interface LegalDoc { title: string; description: string; eyebrow: string; h1: string; updated: string; sections: readonly Section[] }

const mail = `<a href="mailto:${CONTACT}">${CONTACT}</a>`;

const terms: Record<Lang, LegalDoc> = {
  en: {
    title: "Terms of use · Lockpick",
    description: "The terms for using the Lockpick CLI, desktop app, website and paid plans.",
    eyebrow: "Legal",
    h1: "Terms of use",
    updated: "Last updated: December 6, 2026",
    sections: [
      ["Short version", [
        "The Lockpick CLI and desktop app are free and open source (AGPL-3.0). They run on your computer and give no guarantee: Lockpick checks for common holes, it does not prove that an app is secure.",
        "Only scan code and systems that are yours or that you are allowed to test.",
        "Paid plans are billed through Stripe, renew until you cancel, and can be cancelled at any time. You can get your money back within 7 days of any payment (see the <a href=\"/refunds\">refund policy</a>).",
      ]],
      ["Who we are", [
        "Lockpick is offered by the company identified on the <a href=\"/contact\">contact page</a>, based in Brazil. In these terms, “we” means that company and “you” means the person or organisation using Lockpick.",
      ]],
      ["The open source software", [
        "The CLI, the desktop app, the scanning engine and the rules are licensed under the GNU Affero General Public License v3.0 (AGPL-3.0). That license, not these terms, governs what you may do with the source code. A commercial license is available for those who cannot use the AGPL (see Enterprise).",
        "The software runs on your machine. A scan does not send your code, your findings or your reports to us.",
        "“Lockpick” and the logo are trademarks; their use is described in TRADEMARKS.md in the repository.",
      ]],
      ["Use it on what is yours", [
        "Use Lockpick only on code, databases, sites and accounts that you own or that you have written permission to test. Testing third-party systems without authorisation may be a crime (in Brazil, art. 154-A of the Penal Code).",
        "Do not use Lockpick, this site or our services to attack, overload or probe systems of others, to bypass limits of our services, or to break the law.",
      ]],
      ["No guarantee of security", [
        "Lockpick is an automated check of known patterns. It can miss problems and it can report problems that are not real. A clean report does not mean an app is secure, and it does not replace a review by a security professional.",
        "Fixes written by Lockpick are re-checked by Lockpick, but you decide whether to apply them. Review them, keep your code under version control and test before deploying.",
      ]],
      ["Paid plans", [
        "Pro and Team add cloud features to the free software. What each plan includes, and what is still marked “coming soon”, is listed on the pricing section of this site at the time you buy.",
        "Payments are processed by Stripe. We never see or store your full card number. Prices are shown in Brazilian reais (R$) for customers in Brazil and in US dollars (US$) elsewhere; taxes are added where the law requires.",
        "Subscriptions renew automatically at the end of each period (monthly or yearly) until you cancel. You can cancel at any time; you keep the plan until the end of the period you paid for, and nothing more is charged.",
        "We will tell you by email at least 30 days before a price change affects your subscription. If you do not agree, you can cancel before it takes effect.",
        "If a payment fails, we retry for up to 7 days and then move the account back to Free. Your local software keeps working; only the cloud features stop.",
      ]],
      ["Founder pre-sale", [
        "Before Pro opens we may sell a yearly “Pro Founder” plan in advance. The offer states the date by which Pro will be delivered. If it is not delivered by that date, you get a full refund automatically, and you can ask for a full refund at any time before it is delivered.",
      ]],
      ["Your account and your data", [
        "Accounts arrive with the paid plans. You are responsible for keeping access to your account safe. Our <a href=\"/privacy\">privacy policy</a> explains what we collect and why.",
        "You can export your data and close your account at any time. When the account is closed, we delete its data as described in the privacy policy.",
      ]],
      ["Availability", [
        "We work to keep the site and the cloud features available, but we do not promise uninterrupted service unless a separate agreement (such as an Enterprise contract with an SLA) says so. The local software does not depend on our servers.",
      ]],
      ["Liability", [
        "To the extent allowed by law, the free software is provided “as is”, without warranties, as stated in the AGPL-3.0.",
        "For paid plans, our total liability for any claim is limited to the amount you paid us in the 12 months before the event. This limit does not apply where the law does not allow it, including the rights of consumers under Brazil's Consumer Protection Code (CDC).",
      ]],
      ["Changes and termination", [
        "We may update these terms. The new version is posted here with a new date; if a change materially affects a paid plan, we email you at least 30 days before it applies.",
        "We may suspend an account that breaks these terms, such as one used to attack others. Except in urgent cases, we tell you why first and give you time to respond.",
      ]],
      ["Law and contact", [
        "These terms are governed by the laws of Brazil. If you are a consumer, you may go to the courts of your own domicile; otherwise, the courts of our registered office have jurisdiction.",
        `Questions about these terms: ${mail}.`,
      ]],
    ],
  },
  pt: {
    title: "Termos de uso · Lockpick",
    description: "Os termos para usar a CLI, o app desktop, o site e os planos pagos do Lockpick.",
    eyebrow: "Jurídico",
    h1: "Termos de uso",
    updated: "Última atualização: 6 de dezembro de 2026",
    sections: [
      ["Em resumo", [
        "A CLI e o app desktop do Lockpick são gratuitos e de código aberto (AGPL-3.0). Rodam no seu computador e não dão garantia: o Lockpick procura as falhas comuns, ele não prova que um app é seguro.",
        "Só varra código e sistemas que são seus ou que você tem autorização para testar.",
        "Os planos pagos são cobrados pela Stripe, renovam até você cancelar e podem ser cancelados a qualquer momento. Você pode receber o dinheiro de volta em até 7 dias depois de qualquer pagamento (veja a <a href=\"/reembolso\">política de reembolso</a>).",
      ]],
      ["Quem somos", [
        "O Lockpick é oferecido pela empresa identificada na <a href=\"/pt/contato\">página de contato</a>, com sede no Brasil. Nestes termos, “nós” é essa empresa e “você” é a pessoa ou organização que usa o Lockpick.",
      ]],
      ["O software de código aberto", [
        "A CLI, o app desktop, o motor de varredura e as regras são licenciados pela GNU Affero General Public License v3.0 (AGPL-3.0). É essa licença, e não estes termos, que diz o que você pode fazer com o código-fonte. Existe licença comercial para quem não pode usar a AGPL (veja Enterprise).",
        "O software roda na sua máquina. Uma varredura não envia para nós o seu código, os achados nem os laudos.",
        "“Lockpick” e o logo são marcas; o uso delas está descrito no TRADEMARKS.md do repositório.",
      ]],
      ["Use no que é seu", [
        "Use o Lockpick só em código, bancos, sites e contas que são seus ou que você tem autorização por escrito para testar. Testar sistemas de terceiros sem autorização pode ser crime (art. 154-A do Código Penal).",
        "Não use o Lockpick, este site ou os nossos serviços para atacar, sobrecarregar ou sondar sistemas alheios, para contornar limites dos nossos serviços ou para descumprir a lei.",
      ]],
      ["Sem garantia de segurança", [
        "O Lockpick é uma checagem automática de padrões conhecidos. Ele pode deixar passar problemas e pode apontar problemas que não existem. Um laudo limpo não quer dizer que o app é seguro e não substitui a revisão de um profissional de segurança.",
        "As correções escritas pelo Lockpick são reconferidas pelo Lockpick, mas quem decide aplicar é você. Revise, mantenha o código no controle de versão e teste antes de publicar.",
      ]],
      ["Planos pagos", [
        "O Pro e o Time somam funções na nuvem ao software gratuito. O que cada plano inclui, e o que ainda está marcado como “em breve”, é o que aparece na seção de preços deste site na hora da compra.",
        "Os pagamentos são processados pela Stripe. Nós nunca vemos nem guardamos o número completo do seu cartão. Os preços aparecem em reais (R$) para clientes no Brasil e em dólares (US$) no exterior; impostos entram onde a lei manda.",
        "A assinatura renova sozinha no fim de cada período (mensal ou anual) até você cancelar. Você pode cancelar a qualquer momento; continua com o plano até o fim do período pago, e nada mais é cobrado.",
        "Avisamos por e-mail com pelo menos 30 dias de antecedência antes de uma mudança de preço valer para a sua assinatura. Se não concordar, você pode cancelar antes.",
        "Se um pagamento falhar, tentamos de novo por até 7 dias e depois a conta volta para o Free. O software local continua funcionando; só param as funções da nuvem.",
        "Clientes no Brasil recebem nota fiscal de serviço (NFS-e) por e-mail a cada pagamento.",
      ]],
      ["Pré-venda de fundador", [
        "Antes de o Pro abrir, podemos vender adiantado um plano anual “Pro Fundador”. A oferta diz a data até a qual o Pro será entregue. Se não for entregue até essa data, você recebe o reembolso integral automaticamente, e pode pedir o reembolso integral a qualquer momento antes da entrega.",
      ]],
      ["A sua conta e os seus dados", [
        "As contas chegam junto com os planos pagos. Você é responsável por manter seguro o acesso à sua conta. A nossa <a href=\"/privacidade\">política de privacidade</a> explica o que coletamos e por quê.",
        "Você pode exportar os seus dados e encerrar a conta quando quiser. Com a conta encerrada, apagamos os dados dela como descrito na política de privacidade.",
      ]],
      ["Disponibilidade", [
        "Trabalhamos para manter o site e as funções da nuvem no ar, mas não prometemos serviço sem interrupção, salvo quando um contrato à parte (como um Enterprise com SLA) disser. O software local não depende dos nossos servidores.",
      ]],
      ["Responsabilidade", [
        "No limite permitido pela lei, o software gratuito é fornecido “no estado em que se encontra”, sem garantias, como diz a AGPL-3.0.",
        "Nos planos pagos, a nossa responsabilidade total por qualquer reclamação fica limitada ao valor que você nos pagou nos 12 meses anteriores ao fato. Esse limite não vale onde a lei não permite, inclusive para os direitos do consumidor no Código de Defesa do Consumidor (CDC).",
      ]],
      ["Mudanças e encerramento", [
        "Podemos atualizar estes termos. A nova versão sai aqui com nova data; se a mudança afetar de forma relevante um plano pago, avisamos por e-mail com pelo menos 30 dias de antecedência.",
        "Podemos suspender uma conta que descumpra estes termos, como uma usada para atacar terceiros. Salvo em caso urgente, avisamos antes o motivo e damos prazo para você responder.",
      ]],
      ["Lei e contato", [
        "Estes termos seguem as leis do Brasil. Se você é consumidor, pode recorrer ao foro do seu domicílio; nos demais casos, vale o foro da nossa sede.",
        `Dúvidas sobre estes termos: ${mail}.`,
      ]],
    ],
  },
};

const refund: Record<Lang, LegalDoc> = {
  en: {
    title: "Refund policy · Lockpick",
    description: "Cancel at any time; a full refund within 7 days of any payment, no questions asked.",
    eyebrow: "Legal",
    h1: "Refund policy",
    updated: "Last updated: December 6, 2026",
    sections: [
      ["Short version", [
        "Within 7 days of any payment, you get a full refund, no questions asked.",
        "You can cancel at any time in your account or by email. After cancelling you keep the plan until the end of the period you paid for, and nothing more is charged.",
        "The CLI and the desktop app are free, so you can try everything that runs locally before paying anything.",
      ]],
      ["Full refund within 7 days", [
        "This applies to the first payment and to every renewal, monthly or yearly, wherever you live. It follows the right of withdrawal in art. 49 of Brazil's Consumer Protection Code, and we extend it to every customer.",
      ]],
      ["After 7 days", [
        "Monthly plans: no refund for the current month; cancel and it will not renew.",
        "Yearly plans: within the first 30 days, a full refund. After that, if you ask, we refund the full months not yet used, with no fee.",
      ]],
      ["Founder pre-sale", [
        "A full refund at any time before Pro is delivered. If Pro is not delivered by the date stated in the offer, the refund is automatic: you do not need to ask.",
      ]],
      ["Things we got wrong", [
        "If you were charged twice, charged after cancelling, or a feature you paid for was not delivered as described, write to us: we refund it in full, whatever the date.",
      ]],
      ["How to ask", [
        `Email ${mail} from the address of your account, or use “Cancel” in your account once the dashboard is live. We reply within 2 business days.`,
        "Refunds go back to the same payment method through Stripe. Card refunds usually show up within 5 to 10 business days, depending on your bank; Pix and boleto payments are returned by Pix or bank transfer.",
        "Please ask us before opening a chargeback with your bank: it is faster for you, and the result is the same.",
      ]],
    ],
  },
  pt: {
    title: "Política de reembolso · Lockpick",
    description: "Cancele quando quiser; reembolso integral em até 7 dias depois de qualquer pagamento, sem perguntas.",
    eyebrow: "Jurídico",
    h1: "Política de reembolso",
    updated: "Última atualização: 6 de dezembro de 2026",
    sections: [
      ["Em resumo", [
        "Em até 7 dias depois de qualquer pagamento, você recebe o reembolso integral, sem perguntas.",
        "Você pode cancelar quando quiser, na sua conta ou por e-mail. Depois de cancelar, continua com o plano até o fim do período pago, e nada mais é cobrado.",
        "A CLI e o app desktop são gratuitos: dá para testar tudo o que roda localmente antes de pagar qualquer coisa.",
      ]],
      ["Reembolso integral em até 7 dias", [
        "Vale para o primeiro pagamento e para cada renovação, mensal ou anual. Segue o direito de arrependimento do art. 49 do Código de Defesa do Consumidor, e estendemos esse direito a todos os clientes, inclusive fora do Brasil.",
      ]],
      ["Depois de 7 dias", [
        "Plano mensal: o mês em curso não é reembolsado; cancele e ele não renova.",
        "Plano anual: nos primeiros 30 dias, reembolso integral. Depois disso, se você pedir, devolvemos os meses inteiros ainda não usados, sem multa.",
      ]],
      ["Pré-venda de fundador", [
        "Reembolso integral a qualquer momento antes da entrega do Pro. Se o Pro não for entregue até a data dita na oferta, o reembolso é automático: você não precisa pedir.",
      ]],
      ["Quando o erro é nosso", [
        "Se você foi cobrado duas vezes, cobrado depois de cancelar ou se uma função paga não foi entregue como descrita, escreva para nós: devolvemos tudo, qualquer que seja a data.",
      ]],
      ["Como pedir", [
        `Escreva para ${mail} a partir do e-mail da sua conta, ou use “Cancelar” na sua conta quando o painel estiver no ar. Respondemos em até 2 dias úteis.`,
        "O reembolso volta pela Stripe para o mesmo meio de pagamento. No cartão costuma aparecer em 5 a 10 dias úteis, conforme o banco; pagamentos por Pix e boleto voltam por Pix ou transferência.",
        "Fale com a gente antes de abrir contestação (chargeback) no banco: é mais rápido para você, e o resultado é o mesmo.",
        "Se houve nota fiscal, emitimos o cancelamento ou a nota de ajuste correspondente.",
      ]],
    ],
  },
};

export const legal = { terms, refund };
