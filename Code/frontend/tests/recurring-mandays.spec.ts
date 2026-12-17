import { expect, test } from '@playwright/test';

test.describe('Recurring MA & Man-Day Quotas', () => {
  test('navigate to man-days and recurring MA modules', async ({ page }) => {
    await page.goto('/');

    await page.getByTestId('nav-mandays').click();
    await expect(page.getByTestId('mandays-view')).toBeVisible();

    await page.getByTestId('nav-recurring').click();
    await expect(page.getByTestId('recurring-view')).toBeVisible();
  });
});
