import { expect, test } from '@playwright/test';

test.describe('Documents Module', () => {
  test('navigate to documents workspace and open new document drawer', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('nav-documents').click();
    await expect(page.getByTestId('documents-view')).toBeVisible();

    await expect(page.getByTestId('new-doc-btn')).toBeVisible();
    await page.getByTestId('new-doc-btn').click();
    await expect(page.getByTestId('documents-search-input')).toBeVisible();
  });
});
