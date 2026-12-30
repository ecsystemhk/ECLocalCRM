import { expect, test } from '@playwright/test';

test.describe('Settings & Diagnostics Module', () => {
  test('verify 4 settings tabs, numbering preview, vault path, and version diagnostics', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('nav-settings').click();
    await expect(page.getByTestId('settings-view')).toBeVisible();

    // Tab 1: Company & Banking (default)
    await expect(page.getByTestId('save-company-btn')).toBeVisible();

    // Tab 2: Documents & Numbering
    await page.getByTestId('filter-tab-documents').click();
    await expect(page.getByTestId('save-patterns-btn')).toBeVisible();
    await expect(page.getByTestId('save-export-btn')).toBeVisible();

    // Tab 3: Storage & Backups
    await page.getByTestId('filter-tab-storage').click();
    await expect(page.getByTestId('vault-root-path-input')).toBeVisible();
    await expect(page.getByTestId('save-vault-btn')).toBeVisible();

    // Tab 4: About & Diagnostics
    await page.getByTestId('filter-tab-advanced').click();
    await expect(page.getByTestId('about-governance-section')).toBeVisible();
    await expect(page.getByTestId('backend-version-value')).toHaveText('V1.0.10');
    await expect(page.getByTestId('frontend-version-value')).toHaveText('V1.0.10');
    await expect(page.getByTestId('sql-revision-value')).toHaveText('REV006');
  });
});
