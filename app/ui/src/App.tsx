// SPDX-License-Identifier: GPL-3.0-or-later
// Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

// A placeholder until the app shell exists, so every UI check has a real page to run on.
export function App() {
  return (
    <main className="flex min-h-screen flex-col items-center justify-center gap-2 bg-background text-foreground">
      <h1 className="text-2xl font-semibold">Mirra</h1>
      <p className="text-muted-foreground">Show any game on Discord</p>
    </main>
  );
}
