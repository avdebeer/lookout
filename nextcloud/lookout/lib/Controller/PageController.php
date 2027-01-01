<?php
declare(strict_types=1);
namespace OCA\Lookout\Controller;

use OCP\AppFramework\Controller;
use OCP\AppFramework\Http\Attribute\NoAdminRequired;
use OCP\AppFramework\Http\Attribute\NoCSRFRequired;
use OCP\AppFramework\Http\TemplateResponse;
use OCP\IRequest;
use OCP\IUserSession;
use OCP\IURLGenerator;
use OCP\Util;

final class PageController extends Controller {
    public function __construct(IRequest $request, private IUserSession $session, private IURLGenerator $urls) {
        parent::__construct('lookout', $request);
    }

    #[NoAdminRequired]
    #[NoCSRFRequired]
    public function index(): TemplateResponse {
        Util::addStyle('lookout', 'style');
        Util::addScript('lookout', 'ical');
        Util::addScript('lookout', 'workspace');
        return new TemplateResponse('lookout', 'main', [
            'uid' => $this->session->getUser()->getUID(),
            'base' => $this->urls->getAbsoluteURL('/'),
        ]);
    }
}
