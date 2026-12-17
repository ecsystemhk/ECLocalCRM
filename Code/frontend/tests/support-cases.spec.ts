import { expect, test } from '@playwright/test';

test.describe('Support Cases Module', () => {
  test('open support cases view and verify new case drawer defaults', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('nav-support').click();
    await expect(page.getByTestId('support-cases-view')).toBeVisible();

    await page.getByTestId('new-support-case-btn').click();
    await expect(page.getByRole('button', { name: /Create Support Case|建立支援個案/ })).toBeVisible();
  });
});
