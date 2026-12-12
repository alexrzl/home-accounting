<template>
  <!--
    Иконки интерфейса (line 1.5, currentColor). Источник: branding/ui-icons/sprite-line.svg.
    Вставляется один раз в App.vue; использование: <AppIcon name="receipt" />.
    Duotone-вариант лежит в branding/ui-icons/sprite-duotone.svg (пока не используется).
  -->
<svg xmlns="http://www.w3.org/2000/svg" width="0" height="0" style="position:absolute" aria-hidden="true" focusable="false">
  <defs>
    <symbol id="fi-dashboard" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <rect x="3" y="3" width="7.6" height="9" rx="1.7"/>
      <rect x="13.4" y="3" width="7.6" height="5.6" rx="1.7"/>
      <rect x="13.4" y="11.4" width="7.6" height="9.6" rx="1.7"/>
      <rect x="3" y="15" width="7.6" height="6" rx="1.7"/>
    </symbol>

    <symbol id="fi-accounts" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <rect x="2.6" y="6" width="18.8" height="12.6" rx="2.7"/>
      <path d="M2.6 10.1h18.8"/>
      <circle cx="16.7" cy="14.7" r="1.35"/>
    </symbol>

    <symbol id="fi-transactions" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <path d="M3.5 8.6h13.3"/>
      <path d="M13.7 5.4l3.2 3.2-3.2 3.2"/>
      <path d="M20.5 15.4H7.2"/>
      <path d="M10.3 12.2 7.1 15.4l3.2 3.2"/>
    </symbol>

    <symbol id="fi-receipt" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <path d="M6 5.4A2.4 2.4 0 0 1 8.4 3h7.2A2.4 2.4 0 0 1 18 5.4v14.1l-2 1.5-2-1.5-2 1.5-2-1.5-2 1.5Z"/>
      <path d="M9.1 7.9h5.8"/>
      <path d="M9.1 11.5h3.8"/>
    </symbol>

    <symbol id="fi-import" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <path d="M12 3.4v9.5"/>
      <path d="M8.2 9.6 12 13.4l3.8-3.8"/>
      <path d="M4 15.6v2.2a2.6 2.6 0 0 0 2.6 2.6h10.8a2.6 2.6 0 0 0 2.6-2.6v-2.2"/>
    </symbol>

    <symbol id="fi-categories" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <path d="M5.1 2.5h6.4a2 2 0 0 1 1.4.6l7.9 7.9a2 2 0 0 1 0 2.8l-6.4 6.4a2 2 0 0 1-2.8 0l-7.9-7.9a2 2 0 0 1-.6-1.4V4.5a2 2 0 0 1 2-2Z"/>
      <circle cx="7.9" cy="7.9" r="1.5"/>
    </symbol>

    <symbol id="fi-directory" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <rect x="4" y="3.2" width="16" height="17.6" rx="2.2"/>
      <path d="M8.4 3.2v17.6"/>
      <path d="M11.7 8.4h5.1"/>
      <path d="M11.7 12.5h3.5"/>
    </symbol>

    <symbol id="fi-rates" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <circle cx="9.6" cy="12" r="6.1"/>
      <path d="M17.2 7.4a6.1 6.1 0 0 1 0 9.2"/>
    </symbol>

    <symbol id="fi-cloud" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <path d="M17.3 19H7.6a6.6 6.6 0 1 1 1.1-13.1 5.9 5.9 0 0 1 10.9 3.2 4.4 4.4 0 0 1-2.3 9.9Z"/>
    </symbol>

    <symbol id="fi-budgets" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <path d="M3.6 16.4a8.4 8.4 0 1 1 16.8 0"/>
      <path d="M12 16.4l4-5.4"/>
      <circle cx="12" cy="16.4" r="1.4"/>
    </symbol>

    <symbol id="fi-reports" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <rect x="4" y="12.4" width="3.6" height="8" rx="1.3"/>
      <rect x="10.2" y="6.6" width="3.6" height="13.8" rx="1.3"/>
      <rect x="16.4" y="9.8" width="3.6" height="10.6" rx="1.3"/>
    </symbol>

    <symbol id="fi-settings" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <path d="M3.5 8h3.4"/>
      <path d="M11.3 8h9.2"/>
      <circle cx="9.1" cy="8" r="2.2"/>
      <path d="M3.5 16h9.2"/>
      <path d="M17.1 16h3.4"/>
      <circle cx="14.9" cy="16" r="2.2"/>
    </symbol>

    <symbol id="fi-menu" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <path d="M4 6.6h16"/>
      <path d="M4 12h16"/>
      <path d="M4 17.4h16"/>
    </symbol>

    <symbol id="fi-sidebar" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <rect x="3.2" y="4.4" width="17.6" height="15.2" rx="2.4"/>
      <path d="M9.4 4.4v15.2"/>
      <path d="M14.8 9.6 12.4 12l2.4 2.4"/>
    </symbol>

    <symbol id="fi-sun" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <circle cx="12" cy="12" r="4.2"/>
      <path d="M12 2.9v2.1M12 19v2.1M2.9 12h2.1M19 12h2.1M5.5 5.5l1.5 1.5M17 17l1.5 1.5M18.5 5.5 17 7M7 17l-1.5 1.5"/>
    </symbol>

    <symbol id="fi-moon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/>
    </symbol>

    <symbol id="fi-plus" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <path d="M12 5.2v13.6"/>
      <path d="M5.2 12h13.6"/>
    </symbol>

    <symbol id="fi-close" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <path d="M6.2 6.2l11.6 11.6"/>
      <path d="M17.8 6.2 6.2 17.8"/>
    </symbol>

    <symbol id="fi-search" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <circle cx="10.9" cy="10.9" r="6.3"/>
      <path d="M15.6 15.6l4.6 4.6"/>
    </symbol>

    <symbol id="fi-sync" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <path d="M20.6 12a8.6 8.6 0 1 1-2.5-6.1"/>
      <path d="M20.8 3.6v5.1h-5.1"/>
    </symbol>
  </defs>
</svg>

</template>
