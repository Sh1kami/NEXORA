import { Radar, BookOpen, Building2, CircleUserRound, Heart, Info, Sparkles, Archive, ArrowDownLeft, ArrowUpRight, ChartNoAxesCombined, Clock3, Ellipsis, Goal, House, KeyRound, Layers3, List, Medal, Package, Settings, Trophy, Users, Wallet } from 'lucide-svelte';

import { donationUiEnabled } from '../../assets/release-features';

export const routeGroups = [
  { id:'finance', title: 'Финансы', items: [
    { id: 'home', title: 'Сегодня', icon: House },
    { id: 'accounts', title: 'Баланс', icon: Wallet },
    { id: 'history', title: 'История', icon: List },
    { id: 'income', title: 'Доходы', icon: ArrowDownLeft },
    { id: 'expense', title: 'Расходы', icon: ArrowUpRight },
    { id: 'analytics', title: 'Аналитика', icon: ChartNoAxesCombined },
  ] },
  { id:'game', title: 'Игра', items: [
    { id: 'goals', title: 'Цели', icon: Goal },
    { id: 'trade', title: 'Перекуп', icon: Package },
    { id: 'vexora', title: 'VEXORA', icon: Radar },
    { id: 'stock', title: 'Склад', icon: Archive },
    { id: 'farm', title: 'Фарм', icon: Clock3 },
    { id: 'assets', title: 'Имущество', icon: Building2 },
    { id: 'rentals', title: 'Аренда', icon: KeyRound },
  ] },
  { id:'community', title: 'Сообщество', items: [
    { id: 'players', title: 'Игроки', icon: Users },
    { id: 'rankings', title: 'Рейтинги', icon: Medal },
    { id: 'achievements', title: 'Достижения', icon: Trophy },
    ...(donationUiEnabled ? [{ id: 'supporters', title: 'Поддержка проекта', icon: Heart }] : []),
  ] },
  { id:'application', title: 'Приложение', items: [
    { id: 'legal', title: 'Правовой центр', icon: BookOpen },
    { id: 'assistant', title: 'NEXORA AI', icon: Sparkles },
    { id: 'profile', title: 'Мой профиль', icon: CircleUserRound },
    { id: 'about', title: 'О программе', icon: Info },
    { id: 'widgets', title: 'Виджеты', icon: Layers3 },
    { id: 'settings', title: 'Настройки', icon: Settings },
  ] },
];

export const routes = routeGroups.flatMap(group => group.items);
export const simpleRoutes = [
  { id: 'home', title: 'Сегодня', icon: House },
  { id: 'goals', title: 'Цели', icon: Goal },
  { id: 'trade', title: 'Перекуп', icon: Package },
  { id: 'farm', title: 'Фарм', icon: Clock3 },
  { id: 'more', title: 'Ещё', icon: Ellipsis },
];
// Keep every existing route reachable. In the easy workspace the familiar
// account/history/settings/market anchors appear before detailed sections.
const essentials=['accounts','history','profile','settings','vexora'];
export const moreGroups = [
  {id:'simpleEssentials',title:'Самое нужное',items:essentials.flatMap(id=>routes.filter(route=>route.id===id))},
  ...routeGroups.map(group=>({...group,items:group.items.filter(route=>!essentials.includes(route.id)&&!simpleRoutes.some(item=>item.id===route.id))})),
];
