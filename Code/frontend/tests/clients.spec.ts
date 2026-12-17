import { expect, test } from '@playwright/test';

test.describe('Clients Module', () => {
  test('create, search, and view client 360 hub', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('nav-clients').click();
    await expect(page.getByTestId('clients-view')).toBeVisible();

    await page.getByTestId('new-client-btn').click();
    await page.getByTestId('client-input-customer-no').fill('901');
    await page.getByTestId('client-input-company-name').fill('Core Test Holdings Ltd');
    await page.getByTestId('client-input-contact').fill('Jordan Lee');
    await page.getByTestId('client-input-email').fill('jordan@coretest.example');
    await page.getByTestId('save-client-submit-btn').click();

    await expect(page.getByText('Core Test Holdings Ltd').first()).toBeVisible();

    await page.getByTestId('client-search-input').fill('Core Test');
    await expect(page.getByText('#901').first()).toBeVisible();
  });
});
