import { Archive, ArrowDownLeft, ArrowUpRight, ChartNoAxesCombined, Clock3, Ellipsis, Goal, House, KeyRound, Layers3, List, Medal, Package, Settings, Trophy, Users, Wallet } from 'lucide-svelte';

export const routeGroups = [
  { title: 'Финансы', items: [
    { id: 'home', title: 'Сегодня', icon: House },
    { id: 'accounts', title: 'Счета', icon: Wallet },
    { id: 'history', title: 'История', icon: List },
    { id: 'income', title: 'Доходы', icon: ArrowDownLeft },
    { id: 'expense', title: 'Расходы', icon: ArrowUpRight },
    { id: 'analytics', title: 'Аналитика', icon: ChartNoAxesCombined },
  ] },
  { title: 'Игра', items: [
    { id: 'goals', title: 'Цели', icon: Goal },
    { id: 'trade', title: 'Перекуп', icon: Package },
    { id: 'stock', title: 'Склад', icon: Archive },
    { id: 'farm', title: 'Фарм', icon: Clock3 },
    { id: 'rentals', title: 'Аренда', icon: KeyRound },
  ] },
  { title: 'Сообщество', items: [
    { id: 'players', title: 'Игроки', icon: Users },
    { id: 'rankings', title: 'Рейтинги', icon: Medal },
    { id: 'achievements', title: 'Достижения', icon: Trophy },
  ] },
  { title: 'Приложение', items: [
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
export const moreGroups = routeGroups.map(group => ({
  ...group,
  items: group.items.filter(route => !simpleRoutes.some(item => item.id === route.id)),
}));
