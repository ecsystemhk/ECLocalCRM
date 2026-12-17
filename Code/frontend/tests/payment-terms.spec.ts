import { expect, test } from '@playwright/test';

test.describe('Payment Terms & Auto Due Date', () => {
  test('system default, client override, and auto-calculated invoice due date', async ({ page }) => {
    await page.goto('/');

    // 1. Configure system default payment term in Settings
    await page.getByTestId('nav-settings').click();
    await page.getByTestId('filter-tab-documents').click();
    await page.getByTestId('default-payment-term-select').selectOption('NET_15');
    await page.getByTestId('save-export-btn').click();
    await expect(page.getByTestId('default-payment-term-select')).toHaveValue('NET_15');

    // 2. Create a client with EOM_NEXT payment term override
    await page.getByTestId('nav-clients').click();
    await page.getByTestId('new-client-btn').click();
    await page.getByTestId('client-input-company-name').fill('EOM Settlement Co Ltd');
    await page.getByTestId('client-input-payment-term').selectOption('EOM_NEXT');
    await page.getByTestId('save-client-submit-btn').click();
    await expect(page.getByText('EOM Settlement Co Ltd').first()).toBeVisible();

    // 3. Create Invoice for that client and verify auto-calculated due date
    await page.getByTestId('nav-documents').click();
    await page.getByTestId('new-doc-btn').click();
    await page.getByTestId('doc-input-type').selectOption('Invoice');
    await page
      .getByTestId('doc-input-client')
      .selectOption({ label: 'EOM Settlement Co Ltd' });
    await page.getByTestId('doc-input-issue-date').fill('2026-11-12');
    await expect(page.getByTestId('doc-input-due-date')).toHaveValue('2026-12-31');
  });
});
