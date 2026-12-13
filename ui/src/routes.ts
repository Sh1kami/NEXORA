import { Archive, ChartNoAxesCombined, Clock3, Goal, House, Layers3, List, Package, Settings, Trophy, Users, Wallet, ArrowDownLeft, ArrowUpRight, KeyRound, Medal } from 'lucide-svelte';
export const routes=[
  {id:'home',title:'Сегодня',icon:House}, {id:'goals',title:'Цели',icon:Goal},
  {id:'trade',title:'Перекуп',icon:Package}, {id:'stock',title:'Склад',icon:Archive},
  {id:'farm',title:'Фарм',icon:Clock3}, {id:'accounts',title:'Счета',icon:Wallet},
  {id:'history',title:'История',icon:List}, {id:'income',title:'Доходы',icon:ArrowDownLeft},
  {id:'expense',title:'Расходы',icon:ArrowUpRight}, {id:'rentals',title:'Аренда',icon:KeyRound},
  {id:'analytics',title:'Аналитика',icon:ChartNoAxesCombined}, {id:'players',title:'Игроки',icon:Users},
  {id:'rankings',title:'Рейтинги',icon:Medal}, {id:'achievements',title:'Достижения',icon:Trophy},
  {id:'widgets',title:'Виджеты',icon:Layers3}, {id:'settings',title:'Настройки',icon:Settings}
];
